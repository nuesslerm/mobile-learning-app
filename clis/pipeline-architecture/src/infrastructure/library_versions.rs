//! Stable versioning of every library (`wf check --library-versions`, policy: docs/solutions/architecture/library-versioning.md). A Rust library is
//! registered in libraries.json and its manifest version is the latest one in `registry/index`, released one step at a time; a TypeScript library
//! is private-internal at `0.0.0` and takes its siblings as `workspace:*` (or is published, with a `publishConfig`). Violations that exist today are
//! recorded in `data/library-versions-known.json`, which only shrinks. Read from the tree with no toolchain, like `workspace_crossings`.
use crate::infrastructure::known::{self, find, read_json, Finding};
use serde_json::{json, Value as Json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use toml::Value;

pub const KNOWN: &str = "clis/pipeline/data/library-versions-known.json";
const INDEX: &str = "registry/index";
const DEP_KEYS: [&str; 4] = ["dependencies", "devDependencies", "peerDependencies", "optionalDependencies"];

pub struct Report {
    pub json: Json,
    pub findings: Vec<String>,
}

fn semver(text: &str) -> Option<(u64, u64, u64)> {
    let mut parts = text.split('.');
    let mut next = || parts.next()?.parse::<u64>().ok();
    let found = (next()?, next()?, next()?);
    parts.next().is_none().then_some(found)
}

/// One release after the other: the next patch, the next minor at patch 0, or the next major at 0.0.
fn is_next(a: (u64, u64, u64), b: (u64, u64, u64)) -> bool {
    b == (a.0, a.1, a.2 + 1) || b == (a.0, a.1 + 1, 0) || b == (a.0 + 1, 0, 0)
}

fn manifest(root: &Path, dir: &str) -> Option<Value> {
    std::fs::read_to_string(root.join(dir).join("Cargo.toml")).ok()?.parse().ok()
}

/// The `[package] version`, resolved through `version.workspace = true` to the nearest workspace root above.
fn manifest_version(root: &Path, dir: &str) -> Option<String> {
    let manifest = manifest(root, dir)?;
    let version = manifest.get("package")?.get("version")?;
    if let Some(text) = version.as_str() {
        return Some(text.to_string());
    }
    Path::new(dir).ancestors().skip(1).chain([Path::new("")]).find_map(|up| {
        let workspace = self::manifest(root, &up.to_string_lossy())?;
        Some(workspace.get("workspace")?.get("package")?.get("version")?.as_str()?.to_string())
    })
}

fn index_file(root: &Path, name: &str) -> PathBuf {
    let shard = match name.len() {
        1 => "1".to_string(),
        2 => "2".to_string(),
        3 => format!("3/{}", &name[..1]),
        _ => format!("{}/{}", &name[..2], &name[2..4]),
    };
    root.join(INDEX).join(shard).join(name)
}

fn released_versions(root: &Path, name: &str) -> Option<Vec<String>> {
    let text = std::fs::read_to_string(index_file(root, name)).ok()?;
    Some(text.lines().filter_map(|l| serde_json::from_str::<Json>(l).ok()?["vers"].as_str().map(str::to_string)).collect())
}

fn latest(versions: &[String]) -> Option<&String> {
    versions.iter().filter_map(|v| Some((semver(v)?, v))).max().map(|(_, v)| v)
}

fn catalog(root: &Path) -> Vec<(String, String, bool)> {
    let Some(doc) = read_json(&root.join("libraries.json")) else { return Vec::new() };
    let in_repo = |alias: &Json| doc["registries"].as_array().into_iter().flatten().any(|r| r["alias"] == *alias && r["publish"] == "git-sparse");
    doc["libraries"].as_array().into_iter().flatten().filter_map(|l| Some((l["name"].as_str()?.to_string(), l["path"].as_str()?.to_string(), in_repo(&l["registry"])))).collect()
}

fn library_manifests(root: &Path) -> BTreeSet<String> {
    let mut files = Vec::new();
    crate::workspace_crossings::walk(root, &mut files);
    let mut found = BTreeSet::new();
    for file in files {
        let Some(dir) = file.parent().and_then(|p| p.strip_prefix(root).ok()) else { continue };
        let rel = dir.to_string_lossy().to_string();
        if rel.contains("/tests/fixtures/") || !(rel == "libraries" || rel.starts_with("libraries/")) {
            continue;
        }
        let Some(manifest) = manifest(root, &rel) else { continue };
        if manifest.get("package").is_some() && manifest["package"].get("publish").and_then(Value::as_bool) != Some(false) {
            found.insert(rel);
        }
    }
    found
}

fn crossing_targets(root: &Path) -> BTreeSet<String> {
    let report = crate::workspace_crossings::check(root);
    report.json["crossings"].as_array().into_iter().flatten().filter_map(|c| c["target"].as_str().map(str::to_string)).filter(|t| manifest(root, t).is_some_and(|m| m.get("package").is_some())).collect()
}

fn rust_findings(root: &Path, out: &mut Vec<Finding>) -> usize {
    let registered = catalog(root);
    let mut consumed = library_manifests(root);
    consumed.extend(crossing_targets(root));
    for dir in consumed.iter().filter(|d| !registered.iter().any(|(_, path, _)| path == *d)) {
        out.push(find(format!("rust-unregistered|{dir}"), format!("{dir}: a Rust library (under libraries/, or taken by path from another workspace) with no libraries.json entry; register it and release it to the registry")));
    }
    for (name, path, in_repo) in &registered {
        let Some(manifest_version) = manifest_version(root, path) else {
            out.push(find(format!("rust-no-manifest-version|{name}"), format!("{name}: {path}/Cargo.toml has no readable package version")));
            continue;
        };
        if !in_repo {
            continue;
        }
        let Some(versions) = released_versions(root, name) else {
            out.push(find(format!("rust-unpublished|{name}"), format!("{name}: registered but {INDEX} has no release of it (manifest {manifest_version}); run `wf lib release {name} <bump>`")));
            continue;
        };
        if latest(&versions) != Some(&manifest_version) {
            out.push(find(format!("rust-version-mismatch|{name}"), format!("{name}: manifest {manifest_version} is not the latest released {}; the manifest version is always the latest release", latest(&versions).map_or("none", String::as_str))));
        }
        for pair in versions.windows(2) {
            let (Some(a), Some(b)) = (semver(&pair[0]), semver(&pair[1])) else { continue };
            if b <= a {
                out.push(find(format!("rust-version-order|{name}|{}->{}", pair[0], pair[1]), format!("{name}: {INDEX} lists {} after {}; versions only go up", pair[1], pair[0])));
            } else if !is_next(a, b) {
                out.push(find(format!("rust-version-skipped|{name}|{}->{}", pair[0], pair[1]), format!("{name}: {} followed {}; a release is the next patch, minor or major, never a skip", pair[1], pair[0])));
            }
        }
    }
    for found in crate::library_paths::violations(root) {
        let (manifest, library) = found.split_once(": ").unwrap_or((&found, ""));
        out.push(find(format!("rust-path-dep|{manifest}|{library}"), format!("{manifest}: path dependency on the released library {library}; use version and registry")));
    }
    consumed.len() + registered.iter().filter(|(_, p, _)| !consumed.contains(p)).count()
}

fn ts_dirs(root: &Path) -> Vec<String> {
    crate::ts_packages::manifest_dirs(root)
        .into_iter()
        .filter(|d| {
            let library = d.starts_with("frontend/libraries/") && d.matches('/').count() == 2 || d == "frontend/feature-kit" || (d.starts_with("dbs/") && d.ends_with("/ts") && d.matches('/').count() == 2);
            library && !root.join(d).join("Cargo.toml").exists()
        })
        .collect()
}

fn ts_findings(root: &Path, out: &mut Vec<Finding>) -> usize {
    let dirs = ts_dirs(root);
    let packages: BTreeMap<String, Json> = dirs.iter().filter_map(|d| Some((d.clone(), read_json(&root.join(d).join("package.json"))?))).collect();
    let internal: BTreeSet<&str> = packages.values().filter_map(|p| p["name"].as_str()).collect();
    for (dir, package) in &packages {
        let private = package["private"] == true;
        match package["version"].as_str() {
            None => out.push(find(format!("ts-no-version|{dir}"), format!("{dir}: no version; a library declares one (0.0.0 when private-internal)"))),
            Some(v) if semver(v).is_none() => out.push(find(format!("ts-version|{dir}"), format!("{dir}: version {v} is not x.y.z"))),
            Some(v) if private && v != "0.0.0" => out.push(find(format!("ts-version|{dir}"), format!("{dir}: a private-internal library is 0.0.0, not {v}"))),
            Some(_) => {}
        }
        if !private && package.get("publishConfig").is_none() {
            out.push(find(format!("ts-public-no-publishconfig|{dir}"), format!("{dir}: not private and no publishConfig; mark it private or say where it publishes")));
        }
        for table in DEP_KEYS {
            for (dep, spec) in package[table].as_object().into_iter().flatten() {
                let spec = spec.as_str().unwrap_or("");
                if (internal.contains(dep.as_str()) && spec != "workspace:*") || spec.starts_with("file:") || spec.starts_with("link:") {
                    out.push(find(format!("ts-workspace-dep|{dir}|{dep}"), format!("{dir}: {dep} is `{spec}`; a workspace sibling is `workspace:*`")));
                }
            }
        }
    }
    packages.len()
}

fn gather(root: &Path) -> (Vec<Finding>, usize, usize) {
    let mut found = Vec::new();
    let rust = rust_findings(root, &mut found);
    let ts = ts_findings(root, &mut found);
    found.sort_by(|a, b| a.key.cmp(&b.key));
    found.dedup_by(|a, b| a.key == b.key);
    (found, rust, ts)
}

/// Rewrites the known file from the current findings, keeping each reason it already has.
pub fn write_known(root: &Path) -> usize {
    let (found, _, _) = gather(root);
    let note = "Findings of `wf check --library-versions` that exist today. The file only shrinks: an entry that no longer occurs must be removed, and an entry added since HEAD fails the check. `wf check --library-versions --write-known` rewrites it from the current findings; policy: docs/solutions/architecture/library-versioning.md.";
    known::write(root, KNOWN, note, &found)
}

pub fn check(root: &Path) -> Report {
    let (found, rust, ts) = gather(root);
    let (violations, rows, known_count, baseline) = known::apply(root, KNOWN, &found);
    let json = json!({ "libraries": { "rust": rust, "ts": ts }, "findingsTotal": found.len(), "known": known_count, "baseline": baseline, "new": violations.len(), "findings": rows, "violations": violations });
    Report { json, findings: violations }
}

pub fn count(root: &Path) -> usize {
    check(root).findings.len()
}
