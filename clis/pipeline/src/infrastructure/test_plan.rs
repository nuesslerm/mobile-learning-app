//! `wf ci plan tests`: every test a push needs, decided in one place. Package tests (flow, integration, typecheck,
//! lint, unit, deployment verification) follow pnpm's dependency graph from the changed files, and the crate graph for a package whose crates are
//! projects of their own; the `e2e/*.lua` tests are the focused ones. Each
//! entry says why it was picked. CI pins the exact Nx tasks once and every lane runs its part with `wf test run --lane
//! <lane> --plan <file>` through the Nx cache (`nx.rs`).
use crate::infrastructure::e2e_tests::{self as tq, E2eTest};
use crate::infrastructure::ci_units::RunScope;
use crate::infrastructure::verify::Package;
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::Instant;

const SCRIPTS: [(&str, &str); 9] = [
    ("flow", "test:flow"),
    ("contract", "test:contract"),
    ("typecheck", "typecheck"),
    ("lint", "lint"),
    ("bundle", "check:bundle"),
    ("unit", "test:unit"),
    ("integration", "test:integration"),
    ("e2e", "test:cli-e2e"),
    ("e2e-smoke", "test:cli-e2e-smoke"),
];

/// A path no test can be moved by: docs, markdown, agent configuration and the tests of a crate.
pub(crate) fn inert_path(p: &str) -> bool {
    p.ends_with(".md") || p.starts_with("docs/") || p.starts_with(".agents/") || p.starts_with(".claude/") || (p.starts_with("clis/") && p.contains("/tests/"))
}

/// The workspace root is a package too: in scope when a file outside every package changed, for its typecheck only (its
/// lint leaves the packages to their own lint, and it has no unit script).
pub(crate) const ROOT: &str = "expo-hello-world-app-2-workspace";

/// What the plan covers: every test, the ones a change reaches, or named e2e tests.
pub enum Scope {
    All,
    Changed(Vec<String>),
    Named(Vec<String>),
}

fn script_text(root: &Path, dir: &str, script: &str) -> Option<String> {
    let manifest: Value = serde_json::from_str(&std::fs::read_to_string(root.join(dir).join("package.json")).ok()?).ok()?;
    manifest["scripts"][script].as_str().map(str::to_string)
}

fn scripts_of(root: &Path, dir: &str) -> HashSet<String> {
    let manifest = std::fs::read_to_string(root.join(dir).join("package.json")).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).unwrap_or(Value::Null);
    manifest["scripts"].as_object().map(|m| m.keys().cloned().collect()).unwrap_or_default()
}

/// Why each package is in scope: it owns a changed file, or its crates are reached (`through_crates`), or it depends (through pnpm) on one
/// that is in scope.
fn package_reasons(files: &[String], packages: &[Package], through_crates: Vec<(String, String)>) -> Vec<(String, String)> {
    let dirs: Vec<&str> = packages.iter().map(|p| p.dir.as_str()).collect();
    let owned: HashSet<&str> = files.iter().map(|f| crate::infrastructure::verify::owning_dir(f, &dirs)).collect();
    let mut why: Vec<(String, String)> = packages.iter().filter(|p| owned.contains(p.dir.as_str())).map(|p| (p.name.clone(), "changed".to_string())).collect();
    let known: HashSet<String> = why.iter().map(|(n, _)| n.clone()).collect();
    why.extend(through_crates.into_iter().filter(|(n, _)| !known.contains(n)));
    loop {
        let known: HashSet<String> = why.iter().map(|(n, _)| n.clone()).collect();
        let grown: Vec<(String, String)> = packages
            .iter()
            .filter(|p| !known.contains(&p.name))
            .filter_map(|p| p.deps.iter().find(|d| known.contains(*d)).map(|d| (p.name.clone(), format!("depends on {d} (pnpm)"))))
            .collect();
        if grown.is_empty() {
            return why;
        }
        why.extend(grown);
    }
}

/// Whether a package opts in to a project per crate (`"nx": {"cargoCrates": true}`): Nx then keys its suites on the crates it builds and runs.
fn opts_in_to_crate_projects(root: &Path, dir: &str) -> bool {
    let manifest = std::fs::read_to_string(root.join(dir).join("package.json")).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok());
    manifest.is_some_and(|m| m["nx"]["cargoCrates"] == json!(true))
}

/// The packages that opt in to crate projects and are reached by what their crates build or run, not by a file of their own, as Nx keys their
/// suites: a crate of the package depends (cargo) on a reached crate, runs one (`uses`, flow or integration), or reads a changed file that its
/// flow or integration `inputs` name. Without this, the plan never asks Nx to run the suite of a service for a change in a library it builds.
fn packages_reached_through_crates(root: &Path, scope: &Scope, packages: &[Package], every: &[Crate]) -> Vec<(String, String)> {
    let Scope::Changed(files) = scope else { return Vec::new() };
    let reached = reached_crates(every, scope);
    let mut out = Vec::new();
    for package in packages.iter().filter(|p| opts_in_to_crate_projects(root, &p.dir)) {
        let inside = |c: &&Crate| c.dir == package.dir || c.dir.starts_with(&format!("{}/", package.dir));
        let why = every.iter().filter(inside).find_map(|c| {
            let built = c.deps.iter().find(|d| reached.contains(*d)).map(|d| format!("its crate {} depends on {d} (cargo)", c.name));
            let run = || c.flow_uses.iter().chain(&c.integration_uses).find(|u| reached.contains(*u)).map(|u| format!("its crate {} runs {u}", c.name));
            let read = || files.iter().find(|f| c.flow_files.iter().chain(&c.integration_files).any(|g| glob_matches(g, f))).map(|f| format!("an input of its crate {} changed: {f}", c.name));
            built.or_else(run).or_else(read)
        });
        out.extend(why.map(|why| (package.name.clone(), why)));
    }
    out
}

pub(crate) fn cargo_lint_projects(root: &Path, packages: &[Package]) -> Result<Vec<String>, String> {
    let package_dirs: Vec<&str> = packages.iter().map(|package| package.dir.as_str()).collect();
    let opted_in: HashSet<&str> = package_dirs.iter().copied().filter(|dir| opts_in_to_crate_projects(root, dir)).collect();
    Ok(rust_crates(root)?.into_iter().filter_map(|krate| {
        let owner = crate::infrastructure::verify::owning_dir(&format!("{}/Cargo.toml", krate.dir), &package_dirs);
        (owner.is_empty() || opted_in.contains(owner)).then(|| format!("crate-{}", krate.name))
    }).collect())
}

fn package_tests(root: &Path, scope: &Scope, packages: &[Package]) -> Result<Vec<Value>, String> {
    if matches!(scope, Scope::Named(_)) {
        return Ok(Vec::new());
    }
    let every = rust_crates(root)?;
    let mut in_scope: Vec<(String, String, String)> = match scope {
        Scope::Named(_) => return Ok(Vec::new()),
        Scope::All => packages.iter().map(|p| (p.name.clone(), p.dir.clone(), "all".to_string())).collect(),
        Scope::Changed(files) => {
            let dir_of = |n: &str| packages.iter().find(|p| p.name == n).map(|p| p.dir.clone()).unwrap_or_default();
            let through_crates = packages_reached_through_crates(root, scope, packages, &every);
            package_reasons(files, packages, through_crates).into_iter().map(|(n, why)| (n.clone(), dir_of(&n), why)).collect()
        }
    };
    let dirs: Vec<&str> = packages.iter().map(|p| p.dir.as_str()).collect();
    let root_touched = match scope {
        Scope::All => true,
        Scope::Changed(files) => files.iter().filter(|f| !inert_path(f)).any(|f| crate::infrastructure::verify::owning_dir(f, &dirs).is_empty()),
        Scope::Named(_) => false,
    };
    if root_touched {
        in_scope.push((ROOT.to_string(), ".".to_string(), if matches!(scope, Scope::All) { "all" } else { "a file outside every package changed" }.to_string()));
    }
    in_scope.sort();
    let mut projects = crate::infrastructure::check_projects::discover(root)?;
    if let Ok(edges) = crate::infrastructure::verify::nx_edges(root) {
        crate::infrastructure::check_projects::add_nx_edges(&mut projects, packages, &edges);
    }
    let changed = match scope {
        Scope::Changed(files) => Some(files.as_slice()),
        _ => None,
    };
    let owned_lint: HashSet<&str> = changed.map(|files| crate::infrastructure::check_projects::package_lint_files(files, &projects))
        .unwrap_or_default().iter().map(|file| crate::infrastructure::verify::owning_dir(file, &dirs)).collect();
    let mut out = Vec::new();
    for (kind, script) in SCRIPTS {
        for (name, dir, why) in &in_scope {
            if name == ROOT && kind != "typecheck" {
                continue;
            }
            let scripts = scripts_of(root, dir);
            let script = if script == "lint" && changed.is_some() && scripts.contains("lint:affected") {
                if why == "changed" && !owned_lint.contains(dir.as_str()) {
                    continue;
                }
                "lint:affected"
            } else {
                script
            };
            if scripts.contains(script) {
                out.push(json!({ "kind": kind, "package": name, "dir": dir, "script": script, "command": format!("pnpm --filter {name} run {script}"), "why": [why] }));
            }
        }
    }
    let graph = super::verify::nx_project_graph(root)?;
    for (name, dir, why) in &in_scope {
        let targets = graph["graph"]["nodes"][name]["data"]["targets"].as_object().into_iter().flatten();
        for (target, _) in targets.filter(|(_, config)| config["metadata"]["flowFiles"].is_array()) {
            out.push(json!({ "kind": "flow", "package": name, "dir": dir, "script": target, "command": format!("pnpm exec nx run {name}:{target}"), "why": [why] }));
        }
    }
    for task in crate::infrastructure::check_projects::select(changed, packages, &projects) {
        let Some((kind, _)) = SCRIPTS.iter().find(|(_, script)| *script == task.script) else { continue };
        let name = &task.project.name;
        let target = task.target;
        let why = if changed.is_none() { "all" } else { "changed or reached through dependencies" };
        out.push(json!({ "kind": kind, "package": name, "dir": task.project.dir, "script": target, "command": format!("pnpm exec nx run {name}:{target}"), "why": [why] }));
    }
    out.extend(crate_tests(root, scope, packages, every)?);
    let mut selected: BTreeMap<String, &str> = in_scope.iter().map(|(name, _, why)| (name.clone(), why.as_str())).collect();
    for task in &out {
        if let (Some(name), Some(why)) = (task["crate"].as_str(), task["why"][0].as_str()) {
            selected.entry(format!("crate-{name}")).or_insert(why);
        }
    }
    let probes = deployed_verification_entries(graph, &selected)?;
    out.extend(probes);
    Ok(out)
}

/// A Rust crate of a cargo workspace that no pnpm package wraps (the CLIs): its `tests/flow.rs` is its flow test.
struct Crate {
    name: String,
    dir: String,
    manifest: String,
    deps: Vec<String>,
    e2e_files: Vec<String>,
    e2e_uses: Vec<String>,
    e2e_prerequisites: Vec<String>,
    /// The repo-relative globs of the files the flow tests read beyond the crate: `inputs`, `shared` and the groups' file globs.
    flow_files: Vec<String>,
    /// The crates whose binaries the flow tests run: `uses` and the crates the groups name.
    flow_uses: Vec<String>,
    /// `[package.metadata.integration] inputs`: the repo-relative globs of the files the integration tests read beyond the crate.
    integration_files: Vec<String>,
    /// `[package.metadata.integration] uses`: the crates whose binaries the integration tests run, which the flow tests do not.
    integration_uses: Vec<String>,
    /// `[package.metadata.integration] evidence`: the coverage app (`orca`, `t3`) whose evidence file the suite's method-hit traces refresh.
    integration_evidence: Option<String>,
    /// `[package.metadata.integration.groups]`: the parts of the integration suite that are an Nx task each (`cargo-integration-<group>`), each with its libtest filter.
    integration_groups: Vec<(String, String)>,
    /// `[package.metadata.integration.replay] sets`: the recorded sets a candidate crate replays by feature.
    replay_sets: Vec<String>,
    /// `[package.metadata.integration.replay]` of a mapping crate: `rows` (the crate is one feature) or one table of `rows` and `files` per named feature.
    replay_features: Vec<ReplayFeature>,
}

/// The rows of a recorded set one mapping crate answers, and for a named feature of a larger crate the files that can move them (repo-relative globs;
/// none: the feature replays on every change to the crate).
struct ReplayFeature {
    name: Option<String>,
    rows: Vec<String>,
    files: Vec<String>,
    slices: u64,
}

/// Every crate of the repo's cargo workspaces, with its path dependencies, read from the manifests: the plan job has no
/// Rust toolchain (18 Oct: `cargo metadata` failed there and every crate's flow test went unplanned).
fn rust_crates(root: &Path) -> Result<Vec<Crate>, String> {
    let listed = waits::output(std::process::Command::new("git").args(["ls-files", "*Cargo.toml"]).current_dir(root), std::time::Duration::from_secs(300)).map_err(|e| format!("git ls-files: {e}"))?;
    let read = |file: &str| -> Result<toml::Table, String> {
        let text = std::fs::read_to_string(root.join(file)).map_err(|e| format!("{file}: {e}"))?;
        text.parse::<toml::Table>().map_err(|e| format!("{file}: {e}"))
    };
    let mut out = Vec::new();
    for manifest in String::from_utf8_lossy(&listed.stdout).lines().filter(|m| !m.starts_with("references/")) {
        let ws = read(manifest)?;
        let Some(workspace) = ws.get("workspace").and_then(toml::Value::as_table) else { continue };
        let ws_dir = Path::new(manifest).parent().unwrap_or(Path::new(""));
        let members = workspace.get("members").and_then(toml::Value::as_array).into_iter().flatten().filter_map(toml::Value::as_str).map(|m| ws_dir.join(m));
        let dirs: Vec<std::path::PathBuf> = ws.contains_key("package").then(|| ws_dir.to_path_buf()).into_iter().chain(members).collect();
        for dir in dirs {
            let m = read(&dir.join("Cargo.toml").to_string_lossy())?;
            let name = m.get("package").and_then(|p| p.get("name")).and_then(toml::Value::as_str).ok_or_else(|| format!("{}/Cargo.toml has no package name", dir.display()))?;
            let targets = m.get("target").and_then(toml::Value::as_table).into_iter().flat_map(|t| t.values());
            let sections = ["dependencies", "dev-dependencies", "build-dependencies"].iter().filter_map(|k| m.get(*k)).chain(targets.flat_map(|t| ["dependencies", "dev-dependencies"].into_iter().filter_map(move |k| t.get(k))));
            let mut deps = Vec::new();
            for (key, spec) in sections.filter_map(toml::Value::as_table).flatten() {
                let inherited = spec.get("workspace").and_then(toml::Value::as_bool) == Some(true);
                let path = if inherited { workspace.get("dependencies").and_then(|d| d.get(key)).and_then(|d| d.get("path")).and_then(toml::Value::as_str).map(|p| ws_dir.join(p)) } else { spec.get("path").and_then(toml::Value::as_str).map(|p| dir.join(p)) };
                // a path dependency is named by its own manifest, whatever key the dependent gives it
                if let Some(path) = path {
                    let dep = read(&normalize(&path.join("Cargo.toml")).to_string_lossy())?;
                    deps.extend(dep.get("package").and_then(|p| p.get("name")).and_then(toml::Value::as_str).map(str::to_string));
                }
            }
            let e2e = m.get("package").and_then(|p| p.get("metadata")).and_then(|d| d.get("e2e"));
            let e2e_list = |key: &str| -> Vec<String> { e2e.and_then(|table| table.get(key)).and_then(toml::Value::as_array).into_iter().flatten().filter_map(toml::Value::as_str).map(str::to_string).collect() };
            let e2e_files = e2e_list("inputs").into_iter().map(|g| normalize(&dir.join(g)).to_string_lossy().to_string()).collect();
            let e2e_uses = e2e_list("uses");
            let e2e_prerequisites = e2e_list("prerequisites");
            let flow = m.get("package").and_then(|p| p.get("metadata")).and_then(|d| d.get("flow"));
            if flow.is_some_and(|f| f.get("groups").is_some() || f.get("shared").is_some()) {
                return Err(format!("{}: flow targets are discovered from tests/flow_units, remove flow.groups and flow.shared", dir.join("Cargo.toml").display()));
            }
            let list = |key: &str| -> Vec<String> { flow.and_then(|f| f.get(key)).and_then(toml::Value::as_array).into_iter().flatten().filter_map(toml::Value::as_str).map(str::to_string).collect() };
            let flow_files = list("inputs").into_iter().map(|g| normalize(&dir.join(g)).to_string_lossy().to_string()).collect();
            let flow_uses = list("uses");
            let integration = m.get("package").and_then(|p| p.get("metadata")).and_then(|d| d.get("integration"));
            let integration_list = |key: &str| -> Vec<String> { integration.and_then(|f| f.get(key)).and_then(toml::Value::as_array).into_iter().flatten().filter_map(toml::Value::as_str).map(str::to_string).collect() };
            let groups_table = integration.and_then(|f| f.get("groups")).and_then(toml::Value::as_table);
            let integration_groups: Vec<(String, String)> = groups_table.into_iter().flatten().map(|(g, spec)| (g.clone(), spec.get("filter").and_then(toml::Value::as_str).unwrap_or_default().to_string())).collect();
            let grouped_files: Vec<String> = groups_table.into_iter().flat_map(|t| t.values()).filter_map(|spec| spec.get("files")).filter_map(toml::Value::as_array).flatten().filter_map(toml::Value::as_str).map(str::to_string).collect();
            let integration_files = integration_list("inputs").into_iter().chain(grouped_files).map(|g| normalize(&dir.join(g)).to_string_lossy().to_string()).collect();
            let integration_uses = integration_list("uses");
            let integration_evidence = integration.and_then(|f| f.get("evidence")).and_then(toml::Value::as_str).map(str::to_string);
            let replay = integration.and_then(|f| f.get("replay")).and_then(toml::Value::as_table);
            let strings = |v: Option<&toml::Value>| -> Vec<String> { v.and_then(toml::Value::as_array).into_iter().flatten().filter_map(toml::Value::as_str).map(str::to_string).collect() };
            let replay_sets = strings(replay.and_then(|r| r.get("sets")));
            let mut replay_features: Vec<ReplayFeature> = Vec::new();
            if let Some(r) = replay {
                let slices = |spec: &toml::Table| spec.get("slices").and_then(toml::Value::as_integer).filter(|n| *n > 1).map_or(1, |n| n as u64);
                if r.contains_key("rows") {
                    replay_features.push(ReplayFeature { name: None, rows: strings(r.get("rows")), files: vec![], slices: slices(r) });
                }
                for (feature, spec) in r.iter().filter_map(|(k, v)| v.as_table().map(|t| (k, t))) {
                    let files = strings(spec.get("files")).into_iter().map(|g| normalize(&dir.join(g)).to_string_lossy().to_string()).collect();
                    replay_features.push(ReplayFeature { name: Some(feature.clone()), rows: strings(spec.get("rows")), files, slices: slices(spec) });
                }
            }
            out.push(Crate { name: name.to_string(), dir: normalize(&dir).to_string_lossy().to_string(), manifest: manifest.to_string(), deps, e2e_files, e2e_uses, e2e_prerequisites, flow_files, flow_uses, integration_files, integration_uses, integration_evidence, integration_groups, replay_sets, replay_features });
        }
    }
    Ok(out)
}

/// `a/b/../c` as `a/c`: path dependencies climb out of their crate.
fn normalize(path: &Path) -> std::path::PathBuf {
    let mut out = std::path::PathBuf::new();
    for c in path.components() {
        match c {
            std::path::Component::ParentDir => {
                out.pop();
            }
            std::path::Component::CurDir => {}
            other => out.push(other),
        }
    }
    out
}

/// Whether a repo-relative path matches a glob of `*` (within a segment) and `**` (any number of segments).
pub(crate) fn glob_matches(glob: &str, path: &str) -> bool {
    fn segments(g: &[&str], p: &[&str]) -> bool {
        match (g.first(), p.first()) {
            (None, None) => true,
            (Some(&"**"), _) => segments(&g[1..], p) || (!p.is_empty() && segments(g, &p[1..])),
            (Some(seg), Some(part)) => segment(seg.as_bytes(), part.as_bytes()) && segments(&g[1..], &p[1..]),
            _ => false,
        }
    }
    fn segment(g: &[u8], p: &[u8]) -> bool {
        match (g.first(), p.first()) {
            (None, None) => true,
            (Some(b'*'), _) => segment(&g[1..], p) || (!p.is_empty() && segment(g, &p[1..])),
            (Some(a), Some(b)) => a == b && segment(&g[1..], &p[1..]),
            _ => false,
        }
    }
    segments(&glob.split('/').collect::<Vec<_>>(), &path.split('/').collect::<Vec<_>>())
}

/// A file that decides which projects exist, how they depend on each other, or what a task hashes.
pub(crate) fn shapes_the_nx_graph(file: &str) -> bool {
    let name = file.rsplit('/').next().unwrap_or(file);
    matches!(file, "nx.json" | ".nxignore" | ".gitignore" | "tsconfig.base.json") || file.starts_with("tooling/nx/") || (file.starts_with("e2e/") && file.ends_with(".lua")) || matches!(name, "package.json" | "project.json" | "Cargo.toml")
}

/// Files of a crate that cannot move the Nx cache's contract. Only the modules that drive Nx or plan its tasks (`nx.rs`, `test_plan.rs`,
/// `e2e_tests.rs`, `verify.rs`, the router and binaries), the contract's own tests and their support can; every other module, the help texts and the
/// crate's other flow tests cannot (a change to `legs.rs` ran the 11 minute suite on 31 Oct), and the weekly cold run, which plans every test, is the backstop.
fn outside_the_contract(file: &str) -> bool {
    let name = file.rsplit('/').next().unwrap_or(file);
    if file.contains("/src/help/") {
        return true;
    }
    if file.contains("/src/") {
        return !(matches!(name, "nx.rs" | "e2e_tests.rs" | "task_config.rs" | "test_plan.rs" | "verify.rs" | "lib.rs" | "main.rs") || file.contains("/src/bin/"));
    }
    file.contains("/tests/flow/") && !file.contains("/tests/flow/support/")
}

/// Whether the Nx cache's contract suite runs for a crate that has one: always when the plan is not a change, when the
/// crate is reached through a dependency or through the Nx graph, and when one of its own changed files can move the contract.
fn contract_selected(scope: &Scope, reason: &str, dir: &str) -> bool {
    match scope {
        Scope::Changed(files) if reason == "changed" => files.iter().any(|f| f.starts_with(&format!("{dir}/")) && !outside_the_contract(f)),
        _ => true,
    }
}

/// The contract modules a change is confined to: when every changed file of the crate that can move the contract is a private module of
/// `tests/nx_contract/<layer>/<module>.rs`, only those modules' targets hash differently (the others exclude it); any other file moves all of them.
fn contract_modules_only(scope: &Scope, reason: &str, dir: &str) -> Option<HashSet<String>> {
    let Scope::Changed(files) = scope else { return None };
    if reason != "changed" {
        return None;
    }
    if files.iter().any(|f| !f.starts_with(&format!("{dir}/")) && shapes_the_nx_graph(f)) {
        return None;
    }
    let prefix = format!("{dir}/tests/nx_contract/");
    let mut modules = HashSet::new();
    for file in files.iter().filter(|f| f.starts_with(&format!("{dir}/")) && !outside_the_contract(f)) {
        let parts: Vec<&str> = file.strip_prefix(&prefix)?.split('/').collect();
        let [_layer, name] = parts.as_slice() else { return None };
        modules.insert(name.strip_suffix(".rs")?.to_string());
    }
    Some(modules)
}

/// Live model comparisons run for a full plan or a direct change to the crate.
fn compare_selected(scope: &Scope, reason: &str, dir: &str) -> bool {
    match scope {
        Scope::Changed(files) => reason == "changed" && files.iter().any(|f| f.starts_with(&format!("{dir}/"))),
        _ => true,
    }
}

/// Whether a crate has inline unit tests: a `#[cfg(test)]` module under its src.
fn has_unit_tests(dir: &Path) -> bool {
    std::fs::read_dir(dir).into_iter().flatten().flatten().any(|e| {
        let path = e.path();
        if path.is_dir() {
            has_unit_tests(&path)
        } else {
            path.extension().is_some_and(|x| x == "rs") && std::fs::read_to_string(&path).is_ok_and(|t| t.contains("#[cfg(test)]"))
        }
    })
}

fn flow_entries(root: &Path, c: &Crate, reason: &str) -> Result<Vec<Value>, String> {
    if root.join(&c.dir).join("tests/flow_units").exists() {
        return module_entries(root, c, reason, "flow");
    }
    if !root.join(&c.dir).join("tests/flow.rs").is_file() {
        return Ok(vec![]);
    }
    let command = format!("cargo test --locked -p {} --test flow --manifest-path {}", c.name, c.manifest);
    Ok(vec![json!({ "kind": "flow", "crate": c.name, "dir": c.dir, "manifest": c.manifest, "command": command, "why": [reason] })])
}

fn e2e_entries(root: &Path, c: &Crate, reason: &str, compare: bool) -> Result<Vec<Value>, String> {
    if !root.join(&c.dir).join("tests/e2e.rs").is_file() {
        return Ok(vec![]);
    }
    let mut entries = module_entries(root, c, reason, "e2e")?;
    if !compare {
        entries.retain(|entry| {
            let group = entry["group"].as_str().expect("module_entries supplies the group");
            group != "compare" && !group.starts_with("compare_")
        });
    }
    Ok(entries)
}

fn module_entries(root: &Path, c: &Crate, reason: &str, kind: &str) -> Result<Vec<Value>, String> {
    let graph = super::verify::nx_project_graph(root)?;
    let project = format!("crate-{}", c.name);
    let targets = &graph["graph"]["nodes"][&project]["data"]["targets"];
    let suite = format!("cargo-{kind}");
    let prefix = format!("{suite}-");
    if targets.get(&suite).is_some() {
        return Err(format!("the Nx graph has an unfiltered {project}:{suite} target for a split suite"));
    }
    let mut entries = Vec::new();
    for (name, target) in targets.as_object().into_iter().flatten() {
        let Some(group) = name.strip_prefix(&prefix) else { continue };
        let command = target["options"]["command"].as_str().ok_or_else(|| format!("the Nx target {project}:{name} has no command"))?;
        let tags = target["metadata"]["tags"].as_array().ok_or_else(|| format!("the Nx target {project}:{name} has no module ownership tags"))?;
        let owner = |prefix| {
            let mut matching = tags.iter().filter_map(|tag| tag.as_str()?.strip_prefix(prefix));
            let value = matching.next().filter(|value| !value.is_empty() && matching.next().is_none());
            value.ok_or_else(|| format!("the Nx target {project}:{name} needs exactly one {prefix} tag"))
        };
        let (layer, package, language) = (owner("ring:")?, owner("package:")?, owner("language:")?);
        if package != project || language != "rust" {
            return Err(format!("the Nx target {project}:{name} must be owned by package:{project} and language:rust"));
        }
        entries.push(json!({ "kind": kind, "crate": c.name, "dir": c.dir, "manifest": c.manifest, "command": command, "group": group, "target": name, "layer": layer, "package": package, "language": language, "why": [reason] }));
    }
    if entries.is_empty() {
        return Err(format!("the Nx graph has no {project}:{prefix}* targets"));
    }
    Ok(entries)
}

/// The libtest module of a candidate's replay tests (`tests/integration/replay_features.rs`): one submodule per feature, each an Nx task of its own.
const REPLAY_FILTER: &str = "replay_features::";

/// The recorded sets of `candidate` that hold a row starting with one of `rows` (a row is the `"row":"..."` field of an interaction).
fn replay_sets(root: &Path, candidate: &Crate, rows: &[String]) -> Vec<String> {
    let mut out: Vec<String> = candidate
        .replay_sets
        .iter()
        .filter(|set| {
            let text = std::fs::read_to_string(root.join(&candidate.dir).join("cassettes").join(set).join("interactions.jsonl")).unwrap_or_default();
            rows.iter().any(|r| text.contains(&format!("\"row\":\"{r}")))
        })
        .cloned()
        .collect();
    out.sort();
    out
}

/// The replay entries of the mapping crates under each candidate crate, with one Nx task per configured replay slice: a mapping crate's rows replay when it
/// is reached (changed, or a crate it depends on is), and all of them when the candidate's own wiring is (its own files, its cassettes and inputs, the
/// crates it runs). A feature of a crate that names its files replays alone for a change confined to those files and the features without files.
fn replay_entries(root: &Path, crates: &[Crate], scope: &Scope, reached: &HashSet<String>) -> Vec<Value> {
    let mut out = Vec::new();
    for candidate in crates.iter().filter(|c| !c.replay_sets.is_empty()) {
        let nested = |c: &&Crate| c.dir.starts_with(&format!("{}/", candidate.dir)) && !c.replay_features.is_empty();
        let own_file = |f: &String| f.starts_with(&format!("{}/", candidate.dir)) && !crates.iter().any(|m| f.starts_with(&format!("{}/", m.dir)) && m.dir.len() > candidate.dir.len());
        let wiring = match scope {
            Scope::Changed(files) => files.iter().find(|f| own_file(f) || candidate.integration_files.iter().any(|g| glob_matches(g, f))).map(|f| format!("the candidate's wiring changed: {f}")).or_else(|| candidate.integration_uses.iter().find(|u| reached.contains(*u)).map(|u| format!("its chain runs {u}"))),
            _ => Some("all".to_string()),
        };
        for m in crates.iter().filter(nested) {
            let changed: Vec<&String> = match scope {
                Scope::Changed(files) => files.iter().filter(|f| f.starts_with(&format!("{}/", m.dir))).collect(),
                _ => vec![],
            };
            let through_dep = m.deps.iter().any(|d| reached.contains(d));
            // a change confined to the named files of some features replays those and the features without files
            let confined = m.replay_features.iter().any(|f| !f.files.is_empty()) && !through_dep && !changed.is_empty() && changed.iter().all(|c| m.replay_features.iter().any(|f| f.files.iter().any(|g| glob_matches(g, c))));
            for f in &m.replay_features {
                let mine = match scope {
                    Scope::Changed(_) if !reached.contains(&m.name) => None,
                    Scope::Changed(_) if confined && f.files.is_empty() => Some(format!("its crate {} changed", m.name)),
                    Scope::Changed(_) if confined => f.files.iter().find_map(|g| changed.iter().find(|c| glob_matches(g, c))).map(|c| format!("{c} changed")),
                    Scope::Changed(_) => Some(format!("its crate {} is reached", m.name)),
                    _ => Some("all".to_string()),
                };
                let Some(reason) = mine.or_else(|| wiring.clone()) else { continue };
                let id = match &f.name {
                    Some(n) => format!("{}-{n}", m.name),
                    None => m.name.clone(),
                };
                let sets = replay_sets(root, candidate, &f.rows);
                let rows = f.rows.join(",");
                let filter = format!("{REPLAY_FILTER}{}::", id.replace('-', "_"));
                let command = format!("cargo test --locked -p {} --test integration --manifest-path {} -- --test-threads=1 {filter}", candidate.name, candidate.manifest);
                let verbs: Vec<String> = sets.iter().map(|s| format!("wf mimic replay {}/cassettes/{s} --rows {rows} --gaps check", candidate.dir)).collect();
                for slice in 1..=f.slices {
                    let (target, command) = if f.slices > 1 {
                        (format!("replay-{id}:{slice}"), format!("REPLAY_SHARD={slice}/{} {command}", f.slices))
                    } else {
                        (format!("replay-{id}"), command.clone())
                    };
                    out.push(json!({ "kind": "integration", "crate": candidate.name, "dir": candidate.dir, "manifest": candidate.manifest, "command": command, "group": target, "target": target, "replay": { "crate": m.name, "rows": f.rows, "sets": sets, "verbs": verbs }, "why": [reason] }));
                }
            }
        }
    }
    out
}

/// The rows of `docs/plans/rca-parity/coverage/<app>.json` no evidence serves yet (its `summary.pending`); `None` when the table is missing or unreadable.
fn pending_rows(root: &Path, app: &str) -> Option<u64> {
    std::fs::read_to_string(root.join(format!("docs/plans/rca-parity/coverage/{app}.json"))).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).and_then(|v| v["summary"]["pending"].as_u64())
}

/// A crate's integration entries: the suite, and for a crate with integration groups the rest of it (its filters skipped) and one entry per group,
/// each the Nx task `cargo-integration-<group>` replayed on its own inputs.
fn integration_entry(root: &Path, c: &Crate, reason: &str) -> Vec<Value> {
    if !root.join(&c.dir).join("tests/integration.rs").is_file() {
        return vec![];
    }
    let command = format!("cargo test --locked -p {} --test integration --manifest-path {} -- --test-threads=1", c.name, c.manifest);
    let replays = if c.replay_sets.is_empty() { String::new() } else { format!(" --skip {REPLAY_FILTER}") };
    let skips: String = c.integration_groups.iter().map(|(_, filter)| format!(" --skip {filter}")).collect::<String>() + &replays;
    let rest = json!({ "kind": "integration", "crate": c.name, "dir": c.dir, "manifest": c.manifest, "command": format!("{command}{skips}"), "why": [reason] });
    let groups = c.integration_groups.iter().map(|(g, filter)| json!({ "kind": "integration", "crate": c.name, "dir": c.dir, "manifest": c.manifest, "command": format!("{command} {filter}"), "group": g, "target": format!("cargo-integration-{g}"), "why": [reason] }));
    std::iter::once(rest).chain(groups).collect()
}

fn deployed_verification_entries(graph: &Value, selected: &BTreeMap<String, &str>) -> Result<Vec<Value>, String> {
    let mut entries = Vec::new();
    for (project, node) in graph["graph"]["nodes"].as_object().into_iter().flatten() {
        for (target, config) in node["data"]["targets"].as_object().into_iter().flatten() {
            let Some(probe) = config["metadata"].get("deploymentProbe") else { continue };
            let field = |key| probe[key].as_str().filter(|value| !value.is_empty()).ok_or_else(|| format!("{project}:{target} has no deployment probe {key}"));
            let owner = field("owner")?;
            let name = field("crate")?;
            let dir = field("dir")?;
            let Some(why) = selected.get(owner) else { continue };
            let mut entry = json!({
                "kind": "deployment-verification", "crate": name, "dir": dir,
                "deploymentOwner": owner, "project": project, "target": target,
                "command": "wf test run --lane deployment-verification", "why": [why],
            });
            if owner != format!("crate-{name}") {
                entry["package"] = json!(owner);
            }
            entries.push(entry);
        }
    }
    Ok(entries)
}

fn verified_projects(tests: &[Value]) -> Vec<String> {
    tests.iter().filter_map(|test| test["deploymentOwner"].as_str().map(str::to_string)).collect()
}

/// Whether a changed file of a crate can change what its dependents compile or run: its tests, docs and help texts cannot.
fn moves_dependents(dir: &str, file: &str) -> bool {
    file.strip_prefix(&format!("{dir}/")).is_some_and(|relative| !relative.starts_with("tests/") && !relative.ends_with(".md"))
}

/// The names of every crate a change reaches, the crates inside a pnpm package too: those with a changed file, and those that depend on one
/// whose changed files are not only tests.
fn reached_crates(every: &[Crate], scope: &Scope) -> HashSet<String> {
    let mut reached: HashSet<String> = match scope {
        Scope::Changed(files) => every.iter().filter(|c| files.iter().any(|f| f.starts_with(&format!("{}/", c.dir)))).map(|c| c.name.clone()).collect(),
        Scope::All => every.iter().map(|c| c.name.clone()).collect(),
        Scope::Named(_) => HashSet::new(),
    };
    let mut carrying: HashSet<String> = match scope {
        Scope::Changed(files) => every.iter().filter(|c| files.iter().any(|f| moves_dependents(&c.dir, f))).map(|c| c.name.clone()).collect(),
        _ => reached.clone(),
    };
    loop {
        let grown: Vec<String> = every.iter().filter(|c| !reached.contains(&c.name) && c.deps.iter().any(|d| carrying.contains(d))).map(|c| c.name.clone()).collect();
        carrying.extend(grown.iter().cloned());
        if grown.is_empty() {
            return reached;
        }
        reached.extend(grown);
    }
}

/// The checks of the crates a change reaches, through their own files or a path dependency (cargo), and the flow (and, for a used
/// crate, integration) tests of a crate whose metadata names a changed file or a reached crate. A crate inside a pnpm package is tested by that package.
fn crate_tests(root: &Path, scope: &Scope, packages: &[Package], every: Vec<Crate>) -> Result<Vec<Value>, String> {
    if matches!(scope, Scope::Named(_)) {
        return Ok(Vec::new());
    }
    let wrapped: Vec<String> = packages.iter().filter_map(|p| script_text(root, &p.dir, "test:flow")).collect();
    let reached = reached_crates(&every, scope);
    let crates: Vec<Crate> = every
        .into_iter()
        .filter(|c| !packages.iter().any(|p| c.dir == p.dir || c.dir.starts_with(&format!("{}/", p.dir))))
        .filter(|c| !wrapped.iter().any(|w| w.contains(&format!("-p {} ", c.name))))
        .collect();
    let mut why: Vec<(String, String)> = match scope {
        Scope::Changed(files) => crates.iter().filter(|c| files.iter().any(|f| f.starts_with(&format!("{}/", c.dir)))).map(|c| (c.name.clone(), "changed".to_string())).collect(),
        _ => crates.iter().map(|c| (c.name.clone(), "all".to_string())).collect(),
    };
        // The pipeline contract tests verify the inputs that shape the Nx graph.
    if let Scope::Changed(files) = scope {
        if crates.iter().any(|c| c.name == "pipeline") && !why.iter().any(|(n, _)| n == "pipeline") && files.iter().any(|f| shapes_the_nx_graph(f)) {
            why.push(("pipeline".to_string(), "the Nx graph or its inputs changed (the cache's contract suite)".to_string()));
        }
    }
    let mut carrying: HashSet<String> = match scope {
        Scope::Changed(files) => crates.iter().filter(|c| files.iter().any(|f| moves_dependents(&c.dir, f))).map(|c| c.name.clone()).collect(),
        _ => crates.iter().map(|c| c.name.clone()).collect(),
    };
    if let Scope::Changed(files) = scope {
        if files.iter().any(|f| shapes_the_nx_graph(f)) {
            carrying.extend(why.iter().map(|(n, _)| n.clone()));
        }
    }
    loop {
        let known: HashSet<String> = why.iter().map(|(n, _)| n.clone()).collect();
        let grown: Vec<(String, String)> = crates.iter().filter(|c| !known.contains(&c.name)).filter_map(|c| c.deps.iter().find(|d| carrying.contains(*d)).map(|d| (c.name.clone(), format!("depends on {d} (cargo)")))).collect();
        if grown.is_empty() {
            break;
        }
        carrying.extend(grown.iter().map(|(n, _)| n.clone()));
        why.extend(grown);
    }
    // what only a crate's flow tests read: a file of its flow metadata, or a crate whose binary they run
    let known: HashSet<String> = why.iter().map(|(n, _)| n.clone()).collect();
    let mut flow_only: Vec<(String, String)> = crates
        .iter()
        .filter(|c| !known.contains(&c.name))
        .filter_map(|c| {
            let input = match scope {
                Scope::Changed(files) => files.iter().find(|f| c.flow_files.iter().any(|g| glob_matches(g, f))).map(|f| format!("a flow input changed: {f}")),
                _ => None,
            };
            input.or_else(|| c.flow_uses.iter().find(|u| known.contains(*u)).map(|u| format!("its flow tests run {u}"))).map(|reason| (c.name.clone(), reason))
        })
        .collect();
    flow_only.sort();
    why.sort();
    let mut out = Vec::new();
    let mut integrated: HashSet<String> = HashSet::new();
    for (name, reason) in flow_only {
        let Some(c) = crates.iter().find(|c| c.name == name) else { continue };
        out.extend(flow_entries(root, c, &reason)?);
        // the Nx plugin keys a crate's integration tests on the crates it uses too, not on its flow inputs
        if c.flow_uses.iter().any(|u| known.contains(u)) && integrated.insert(c.name.clone()) {
            out.extend(integration_entry(root, c, &reason));
        }
    }
    // a crate whose integration tests alone read a changed file or run a reached crate (the crates of a pnpm package count: a service's binary)
    let mut integration_only: Vec<(String, String)> = crates
        .iter()
        .filter(|c| !known.contains(&c.name) && !integrated.contains(&c.name))
        .filter_map(|c| {
            let input = match scope {
                Scope::Changed(files) => files.iter().find(|f| c.integration_files.iter().any(|g| glob_matches(g, f))).map(|f| format!("an integration input changed: {f}")),
                _ => None,
            };
            input.or_else(|| c.integration_uses.iter().find(|u| reached.contains(*u)).map(|u| format!("its integration tests run {u}"))).map(|reason| (c.name.clone(), reason))
        })
        .collect();
    integration_only.sort();
    for (name, reason) in integration_only {
        let Some(c) = crates.iter().find(|c| c.name == name) else { continue };
        out.extend(integration_entry(root, c, &reason));
    }
    if let Scope::Changed(files) = scope {
        let reached_packages: HashSet<_> = package_reasons(files, packages, Vec::new()).into_iter().map(|(name, _)| name).collect();
        let reached_prerequisite = |task: &str| task.split_once(':').is_some_and(|(project, _)| {
            reached_packages.contains(project) || project.strip_prefix("crate-").is_some_and(|name| reached.contains(name))
        });
        for c in crates.iter().filter(|c| !known.contains(&c.name)) {
            let input = files.iter().find(|f| c.e2e_files.iter().any(|g| glob_matches(g, f))).map(|f| format!("an e2e input changed: {f}"));
            let reason = input
                .or_else(|| c.e2e_uses.iter().find(|u| reached.contains(*u)).map(|u| format!("its e2e tests run {u}")))
                .or_else(|| c.e2e_prerequisites.iter().find(|task| reached_prerequisite(task)).map(|task| format!("its e2e tests consume {task}")));
            if let Some(reason) = reason {
                out.extend(e2e_entries(root, c, &reason, false)?);
            }
        }
    }
    // a chain that declares `evidence` runs whatever changed (the Nx cache replays it): the bundle it publishes refreshes the table, so a served table must not stop it
    let planned: HashSet<String> = out.iter().filter(|test| test["kind"] == "integration").filter_map(|test| test["crate"].as_str().map(str::to_string)).collect();
    for c in crates.iter().filter(|c| !known.contains(&c.name) && !planned.contains(&c.name)) {
        let Some(app) = c.integration_evidence.as_deref() else { continue };
        let reason = match pending_rows(root, app) {
            Some(0) => format!("its trace bundle keeps the {app} coverage table's evidence current"),
            Some(pending) => format!("{pending} pending row(s) of the {app} coverage table wait for the trace bundle of this suite"),
            None => format!("the {app} coverage table named by `evidence` is missing or unreadable, so its rows cannot be shown served"),
        };
        out.extend(integration_entry(root, c, &reason));
    }
    out.extend(replay_entries(root, &crates, scope, &reached));
    for (name, reason) in why {
        let Some(c) = crates.iter().find(|c| c.name == name) else { continue };
        out.push(json!({ "kind": "clippy", "crate": c.name, "dir": c.dir, "manifest": c.manifest, "command": format!("cargo clippy --locked -p {} --all-targets --manifest-path {} -- -D warnings", c.name, c.manifest), "why": [reason.clone()] }));
        out.extend(flow_entries(root, c, &reason)?);
        if root.join(&c.dir).join("tests/nx_contract.rs").is_file() && contract_selected(scope, &reason, &c.dir) {
            let mut modules = module_entries(root, c, &reason, "contract")?;
            if let Some(only) = contract_modules_only(scope, &reason, &c.dir) {
                modules.retain(|m| m["group"].as_str().is_some_and(|g| only.contains(g)));
            }
            out.extend(modules);
        }
        out.extend(integration_entry(root, c, &reason));
        out.extend(e2e_entries(root, c, &reason, compare_selected(scope, &reason, &c.dir))?);
        if has_unit_tests(&root.join(&c.dir).join("src")) {
            let target = if root.join(&c.dir).join("src/lib.rs").is_file() { "--lib" } else { "--bins" };
            out.push(json!({ "kind": "unit", "crate": c.name, "dir": c.dir, "manifest": c.manifest, "command": format!("cargo test --locked -p {} {target} --manifest-path {}", c.name, c.manifest), "why": [reason] }));
        }
    }
    Ok(out)
}

/// Why an e2e test is picked: its focus alone on a change (owner, 18 Oct), or its name, or --all.
fn e2e_reasons(t: &E2eTest, scope: &Scope) -> Option<Vec<String>> {
    if !t.focus || t.script.is_none() {
        return None;
    }
    let mut why = vec!["focused".to_string()];
    match scope {
        Scope::All => why.push("all".into()),
        Scope::Named(names) => {
            if !names.contains(&t.name) {
                return None;
            }
            why.push("named".into());
        }
        Scope::Changed(paths) => {
            let feature = match t.name.as_str() {
                "tamil-native" => Some("tamil-writing"),
                "rca-native" => Some("coding-agent"),
                "leetcode-native" => Some("leetcode"),
                _ => None,
            };
            let touched = paths.iter().filter(|p| !inert_path(p)).any(|p| {
                let Some(feature) = feature else { return true };
                if let Some(relative) = p.strip_prefix("frontend/mla-tamagui/features/") {
                    return relative.split('/').next() == Some(feature);
                }
                p == &format!("e2e/{}.lua", t.name) || p.starts_with("frontend/mla-tamagui/") || p.starts_with("frontend/libraries/") || p.starts_with("libraries/")
                    || p.starts_with("clis/harness-") || p.starts_with("clis/wf-harness/") || p.starts_with("clis/pipeline/")
                    || p.starts_with("clis/wf/") || p.starts_with(".github/workflows/") || p.starts_with(".github/actions/")
                    || p.starts_with("tooling/nx/") || p.starts_with("patches/") || matches!(p.as_str(), "nx.json" | "pnpm-lock.yaml" | "clis/Cargo.lock")
            });
            if !touched { return None; }
        }
    }
    Some(why)
}

/// Selects tasks before assigning their exact Nx targets and lanes.
pub fn plan(root: &Path, sha: &str, base: Option<&str>, scope: &Scope, books: &[E2eTest], packages: &[Package]) -> Result<Value, String> {
    let mut tasks = package_tests(root, scope, packages)?;
    for test in books.iter().filter(|test| matches!(test.platform.as_str(), "android" | "browser" | "ios")) {
        let Some(why) = e2e_reasons(test, scope) else { continue };
        let units: Vec<String> = test.units.iter().map(|unit| tq::unit_key(unit)).collect();
        tasks.push(json!({ "kind": "e2e", "platform": test.platform, "name": test.name, "script": test.script, "against": test.against, "units": units, "why": why }));
    }
    Ok(json!({ "sha": sha, "base": base, "tasks": tasks }))
}

/// Adds tasks not already selected, by package, crate, runbook name or `all`.
pub fn force(planned: &mut Value, everything: &Value, names: &[String]) {
    let all = names.iter().any(|name| name == "all");
    let key = |task: &Value| {
        let mut bare = task.clone();
        if let Some(fields) = bare.as_object_mut() {
            fields.remove("why");
        }
        bare.to_string()
    };
    let named = |task: &Value| {
        ["package", "crate", "name"].iter()
            .filter_map(|field| task[*field].as_str())
            .any(|value| names.iter().any(|name| name == value || format!("crate-{name}") == value))
    };
    let Some(candidates) = everything["tasks"].as_array() else { return };
    let Some(have) = planned["tasks"].as_array_mut() else { return };
    let mut seen: HashSet<String> = have.iter().map(key).collect();
    for task in candidates {
        if (all || named(task)) && seen.insert(key(task)) {
            let mut forced = task.clone();
            forced["why"] = json!(["forced"]);
            have.push(forced);
        }
    }
}

/// The area of the repository a test belongs to: frontend and the workspace root, CLI, or backend and its libraries.
pub fn area_of(dir: &str) -> &'static str {
    if dir == "." || dir.starts_with("frontend/") {
        "mobile"
    } else if dir.starts_with("clis/") {
        "cli"
    } else {
        "backend"
    }
}

pub const AREAS: [&str; 3] = ["mobile", "cli", "backend"];

/// Keeps the area's tasks and device runbooks, which have no package directory.
pub fn retain_area(plan: &mut Value, area: &str) {
    if let Some(tasks) = plan["tasks"].as_array_mut() {
        tasks.retain(|task| task["dir"].as_str().is_none_or(|dir| area_of(dir) == area));
    }
}

/// The write scope of a lane run: `wf check --pushed` sets `WF_PUSH_TO_DEV` for a push to `dev`, whose HEAD is about to be on
/// origin/dev; every other run is a clean-tree run.
fn lane_cache_scope() -> wf_bucket::cache::Scope {
    if std::env::var_os("WF_PUSH_TO_DEV").is_some_and(|v| !v.is_empty()) { wf_bucket::cache::Scope::Pushed } else { wf_bucket::cache::Scope::Tree }
}

fn parallelism(args: &[String]) -> Result<usize, &'static str> {
    let Some(i) = args.iter().position(|a| a == "--parallel") else { return Ok(4) };
    args.get(i + 1).and_then(|n| n.parse::<usize>().ok()).filter(|n| *n > 0).ok_or("--parallel wants a positive number")
}

pub fn run_pinned_lane(lane: &str, plan: &Value, rest: &[String]) -> i32 {
    let fail = |error: &str| {
        println!("{}", json!({"ok": false, "lane": lane, "error": error}));
        2
    };
    let Some(tags) = plan["lanes"][lane].as_array() else {
        return fail("lane is absent from the pinned test plan");
    };
    let Some(definition) = super::ci_lanes::Lane::from_tags(tags.iter().filter_map(Value::as_str)).filter(|definition| definition.name() == lane) else {
        return fail("lane tags do not match the lane name in the pinned test plan");
    };
    if definition.manual_only() && std::env::var("GITHUB_ACTIONS").is_ok_and(|value| value == "true") {
        return fail("deployment verification requires a manual run outside hosted CI");
    }
    let options = rest.split(|a| a == "--").next().unwrap_or_default();
    if options.iter().any(|a| a == "--count") {
        return print_lane_count(lane, definition.has("android"), plan, options);
    }
    let tests = match options.iter().position(|a| a == "--shard") {
        None => lane_entries(plan, lane),
        Some(i) => match options.get(i + 1).and_then(|v| parse_shard(v)) {
            Some((index, count)) => match shard_in_lane(lane, plan, index, count) {
                Ok(tests) => tests,
                Err(error) => return fail(&error),
            },
            None => return fail("--shard wants <index>/<count> with 1 <= index <= count"),
        },
    };
    if tests.is_empty() {
        if options.iter().any(|a| a == "--probe") {
            println!("{}", json!({"ok": true, "lane": lane, "ran": [], "cached": []}));
        } else {
            println!("{}", json!({"ok": true, "lane": lane, "kinds": []}));
        }
        return 0;
    }
    let root = tq::repo();
    let nx = match crate::infrastructure::nx::bin(&root) {
        Ok(nx) => nx,
        Err(error) => {
            println!("{}", json!({"ok": false, "lane": lane, "error": error, "next": "pnpm install --frozen-lockfile"}));
            return 1;
        }
    };
    let platform = tests[0]["platform"].as_str();
    if tests.iter().any(|test| test["platform"].as_str() != platform) {
        return fail("a lane must use one test runner");
    }
    let scope = RunScope::lane(lane, &definition);
    if let Some(platform) = platform {
        let names = tests.iter().filter_map(|test| test["name"].as_str().map(str::to_string)).collect::<Vec<_>>();
        return run_e2e_lane(&nx, &root, scope, platform, &names, rest);
    }
    if options.iter().any(|a| a == "--fresh") {
        return fail("--fresh is only supported by device and browser tests");
    }
    let parallel = match parallelism(options) {
        Ok(n) => n,
        Err(error) => return fail(error),
    };
    let summary = run_package_lane(&nx, &root, scope, &tests, plan["sha"].as_str().unwrap_or_default(), parallel);
    println!("{summary}");
    i32::from(summary["ok"] != true)
}

/// The wall seconds one shard of a lane is sized for.
pub const SHARD_TARGET_S: u64 = 150;

/// Serial unit seconds a 4-vCPU shard finishes per wall second under `--parallel 4`: a task keeps about two cores busy (CI sampler, Dec 2026).
const IN_SHARD_SPEEDUP: u64 = 2;

/// The kinds a shard runs one task at a time.
fn serial_kind(kind: &str) -> bool {
    matches!(kind, "integration" | "e2e" | "e2e-smoke")
}

/// A lane's shards: its units' seconds over the target times the in-shard speed-up, rounded up. Each shard pays its own setup, so an
/// unmeasured unit is priced at the lane default and an oversized one is only reported, never given a machine to itself.
#[derive(Debug)]
pub(crate) struct LaneDeal {
    pub units: Vec<Vec<String>>,
    pub oversized: Vec<String>,
    pub unmeasured: Vec<String>,
}

pub(crate) fn deal_lane(lane: &str, tests: &[Value], weights: &Weights, target_s: u64, strict: bool, single_device: bool) -> Result<LaneDeal, String> {
    if target_s == 0 {
        return Err("the shard target must be positive".into());
    }
    let keys: std::collections::BTreeSet<String> = tests.iter().map(unit_key).collect();
    let (mut dealt, mut oversized, mut unmeasured) = (Vec::new(), Vec::new(), Vec::new());
    let mut work_s = 0u128;
    for key in keys {
        let cost = match weights.units.get(&key).copied() {
            Some(0) => return Err(format!("{key} of {lane} has a zero weight")),
            Some(cost) => cost,
            None => {
                unmeasured.push(key.clone());
                weights.default
            }
        };
        if cost > target_s {
            if strict {
                return Err(format!("{key} of {lane} takes {cost} s, over the {target_s} s a shard is sized for: split the unit"));
            }
            oversized.push(format!("{key} ({cost} s)"));
        }
        work_s += u128::from(cost);
        dealt.push(key);
    }
    if single_device {
        return Ok(LaneDeal { units: if dealt.is_empty() { Vec::new() } else { vec![dealt] }, oversized, unmeasured });
    }
    let speedup = if tests.iter().any(|t| t["kind"].as_str().is_some_and(serial_kind)) { 1 } else { IN_SHARD_SPEEDUP };
    let count = (work_s.div_ceil(u128::from(target_s * speedup)) as usize).min(dealt.len());
    let at = assign(&dealt, count, weights);
    let mut shards = vec![Vec::new(); count];
    for (key, shard) in dealt.into_iter().zip(at) {
        shards[shard].push(key);
    }
    Ok(LaneDeal { units: shards, oversized, unmeasured })
}

pub(crate) fn warn_lane(lane: &str, deal: &LaneDeal, single_device: bool) {
    for key in &deal.unmeasured {
        let placement = if single_device { "it runs on the single device shard" } else { "it is priced at the lane's default weight" };
        eprintln!("::warning title=unmeasured unit::{key} of {lane} has no measured weight yet: {placement}");
    }
    for key in &deal.oversized {
        eprintln!("::warning title=oversized unit::{key} of {lane} exceeds the shard work target: split it");
    }
}

/// `wf test run --lane <lane> --count`: the shards the lane needs on this push, from the entries of the plan that carry its tags.
fn print_lane_count(lane: &str, single_device: bool, plan: &Value, rest: &[String]) -> i32 {
    let value = |flag: &str| rest.iter().position(|a| a == flag).and_then(|i| rest.get(i + 1));
    let target = if rest.iter().any(|arg| arg == "--target-s") {
        let Some(target) = value("--target-s").and_then(|v| v.parse::<u64>().ok()).filter(|n| *n > 0) else {
            println!("{}", json!({"ok":false,"lane":lane,"error":"--target-s wants a positive number of seconds"}));
            return 2;
        };
        target
    } else {
        SHARD_TARGET_S
    };
    let strict = rest.iter().any(|a| a == "--strict");
    let result = if plan["shards"].is_object() {
        read_lane_deal(lane, plan).and_then(|deal| {
            if target != SHARD_TARGET_S {
                return Err("--target-s cannot override the pinned shard assignment".into());
            }
            if let Some(unit) = deal.oversized.first().filter(|_| strict) {
                return Err(format!("{unit} of {lane} exceeds the shard work target: split the unit"));
            }
            Ok(deal)
        })
    } else {
        read_pinned_weights().and_then(|snapshot| Weights::checked_lane(&snapshot, lane))
            .and_then(|weights| deal_lane(lane, &lane_entries(plan, lane), &weights, target, strict, single_device))
    };
    match result {
        Ok(deal) => {
            warn_lane(lane, &deal, single_device);
            println!("{}", json!({ "ok": true, "lane": lane, "count": deal.units.len(), "target_s": target, "oversized": deal.oversized, "unmeasured": deal.unmeasured }));
            0
        }
        Err(error) => {
            println!("{}", json!({ "ok": false, "lane": lane, "error": error }));
            1
        }
    }
}

/// Every exact task in the pinned lane.
pub fn lane_entries(plan: &Value, lane: &str) -> Vec<Value> {
    let mut seen = HashSet::new();
    plan["tests"].as_array().into_iter().flatten()
        .filter(|test| test["lane"] == lane && test["nxTask"].as_str().is_some_and(|id| seen.insert(id))).cloned().collect()
}

/// `--shard 2/4`: the second of four machines' parts of a package stage.
fn parse_shard(text: &str) -> Option<(usize, usize)> {
    let (index, count) = text.split_once('/')?;
    let (index, count) = (index.parse::<usize>().ok()?, count.parse::<usize>().ok()?);
    (1 <= index && index <= count).then_some((index, count))
}

/// The unit a test deals out as: a package (or crate) with all its kinds goes to one shard, so its tasks share the cache and the build, except the
/// groups of a crate's flow, integration or e2e suite, which are slow tasks of their own and each deal out as a unit.
pub(crate) fn unit_key(t: &Value) -> String {
    if let Some(unit) = t["unit"].as_str() {
        return unit.to_string();
    }
    if let Some(name) = t["name"].as_str() {
        return name.to_string();
    }
    let unit = t["package"].as_str().map(str::to_string).or_else(|| t["crate"].as_str().map(|c| format!("crate-{c}"))).unwrap_or_default();
    match (t["kind"].as_str(), t["group"].as_str()) {
        (Some("flow" | "contract" | "integration" | "e2e"), Some(group)) => format!("{unit}/{group}"),
        _ => unit,
    }
}

/// What each unit of a stage costs on a shard, in seconds (the pinned `shard-weights.json`), and what one costs that is not listed.
pub struct Weights {
    pub units: std::collections::BTreeMap<String, u64>,
    pub default: u64,
}

/// The weights a run deals from: the file the run's first job pinned (`wf ci plan shard-weights --pin`), named by `WF_SHARD_WEIGHTS_FILE` or lying beside the `wf` binary, so every shard
/// deals from one snapshot of what the CI database measured. There is no other source: a job without them fails rather than deal by a guess.
#[cfg(not(test))]
pub(crate) const PINNED_WEIGHTS: &str = "shard-weights.json";

pub(crate) fn read_pinned_weights() -> Result<Value, String> {
    #[cfg(test)]
    return serde_json::from_str(include_str!("../../data/shard-weights.fixture.json")).map_err(|e| e.to_string());
    #[cfg(not(test))]
    {
        let named = std::env::var_os("WF_SHARD_WEIGHTS_FILE").map(PathBuf::from);
        let beside = || std::env::current_exe().ok().and_then(|exe| exe.parent().map(|d| d.join(PINNED_WEIGHTS)));
        let path = named.or_else(beside).ok_or("no path for the pinned shard weights")?;
        let text = std::fs::read_to_string(&path).map_err(|e| format!("no pinned shard weights at {}: {e}", path.display()))?;
        serde_json::from_str(&text).map_err(|e| format!("the pinned shard weights at {} do not parse: {e}", path.display()))
    }
}

#[cfg(test)]
fn pinned_weights() -> Value {
    read_pinned_weights().unwrap_or_else(|e| panic!("{e}"))
}

impl Weights {
    pub(crate) fn checked_lane(snapshot: &Value, lane: &str) -> Result<Weights, String> {
        if snapshot["schema"] != 2 {
            return Err("the pinned shard weights require schema 2".into());
        }
        let entry = snapshot["lanes"].get(lane).ok_or_else(|| format!("lane {lane} is missing from the pinned shard weights"))?;
        let default = entry["default"].as_u64().filter(|v| *v > 0).ok_or_else(|| format!("lane {lane} has an invalid default weight"))?;
        let units = entry["units"].as_object().ok_or_else(|| format!("lane {lane} has no unit weight table"))?.iter().map(|(unit, weight)| {
            weight.as_u64().filter(|v| *v > 0).map(|v| (unit.clone(), v)).ok_or_else(|| format!("lane {lane} has an invalid weight for unit {unit}"))
        }).collect::<Result<_, _>>()?;
        Ok(Weights { units, default })
    }

    /// The weights of several lanes together (units of different lanes never share a key); the default is the largest of theirs.
    #[cfg(test)]
    pub fn of_lanes(lanes: &[&str]) -> Weights {
        let lanes: Vec<String> = lanes.iter().map(|l| l.to_string()).collect();
        Weights::in_file(&pinned_weights(), &lanes)
    }

    #[cfg(test)]
    fn in_file(all: &Value, lanes: &[String]) -> Weights {
        let mut units = std::collections::BTreeMap::new();
        let mut default = 0;
        for lane in lanes {
            let at = &all["lanes"][lane.as_str()];
            units.extend(at["units"].as_object().into_iter().flatten().filter_map(|(k, v)| Some((k.clone(), v.as_u64()?))));
            default = default.max(at["default"].as_u64().unwrap_or(0));
        }
        Weights { units, default: default.max(1) }
    }

    pub(crate) fn cost(&self, key: &str) -> u64 {
        self.units.get(key).copied().unwrap_or(self.default)
    }
}

/// The shard (0-based) of each unit, in the order of `keys`: the units longest first, each onto the shard with the least so far, a tie to the lowest
/// shard and a tie of costs to the name, so every machine of a stage computes the same split from the same plan and the same weights.
pub fn assign(keys: &[String], count: usize, weights: &Weights) -> Vec<usize> {
    assign_onto(keys, count, weights, &[])
}

/// `assign` onto shards that already carry `base` seconds each (a missing entry is none): the deal that fills what another stage left on the same machine.
pub fn assign_onto(keys: &[String], count: usize, weights: &Weights, base: &[u64]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..keys.len()).collect();
    order.sort_by(|a, b| weights.cost(&keys[*b]).cmp(&weights.cost(&keys[*a])).then_with(|| keys[*a].cmp(&keys[*b])));
    let mut load: Vec<u64> = (0..count).map(|s| base.get(s).copied().unwrap_or(0)).collect();
    let mut at = vec![0usize; keys.len()];
    for i in order {
        let shard = (0..count).min_by_key(|s| (load[*s], *s)).unwrap_or(0);
        load[shard] += weights.cost(&keys[i]);
        at[i] = shard;
    }
    at
}

/// One shard's e2e tests by name: the names dealt longest first over the stage's weights, as the package stages' units are.
#[cfg(test)]
fn shard_names(names: &[String], index: usize, count: usize, weights: &Weights) -> Vec<String> {
    let mut keys: Vec<String> = names.to_vec();
    keys.sort();
    keys.dedup();
    let at = assign(&keys, count, weights);
    keys.into_iter().zip(at).filter(|(_, shard)| *shard == index - 1).map(|(name, _)| name).collect()
}

pub(crate) fn shard_in_lane(lane: &str, plan: &Value, index: usize, count: usize) -> Result<Vec<Value>, String> {
    let deal = read_lane_deal(lane, plan)?;
    if deal.units.len() != count {
        return Err(format!("lane {lane} has {} pinned shards, requested {count}", deal.units.len()));
    }
    let units = index.checked_sub(1).and_then(|i| deal.units.get(i)).ok_or_else(|| format!("lane {lane} has no shard {index}/{count}"))?;
    let tests: Vec<Value> = lane_entries(plan, lane).into_iter().filter(|test| units.contains(&unit_key(test))).collect();
    if tests.iter().map(unit_key).collect::<HashSet<_>>().len() != units.len() {
        return Err(format!("lane {lane} has duplicate or unknown units in shard {index}/{count}"));
    }
    Ok(tests)
}

fn read_lane_deal(lane: &str, plan: &Value) -> Result<LaneDeal, String> {
    let deal = plan["shards"].get(lane).ok_or_else(|| format!("lane {lane} has no pinned shard assignment"))?;
    (|| -> serde_json::Result<LaneDeal> {
        Ok(LaneDeal {
            units: serde_json::from_value(deal["units"].clone())?,
            oversized: serde_json::from_value(deal["oversized"].clone())?,
            unmeasured: serde_json::from_value(deal["unmeasured"].clone())?,
        })
    })().map_err(|e| format!("invalid pinned shard assignment for {lane}: {e}"))
}

/// Deployment verification tells each test the commit its service should run (`WF_EXPECTED_REVISIONS`, by service name): the
/// pushed `sha` unless the push left the service's graph alone, when it still runs the commit its image was built from.
fn run_package_lane(nx: &Path, root: &Path, scope: RunScope<'_>, tests: &[Value], sha: &str, parallel: usize) -> Value {
    let stage = scope.label();
    let key = scope.label_key();
    let shim = match wf_bucket::cache::Shim::start(root, lane_cache_scope()) {
        Ok(shim) => shim,
        Err(error) => return json!({ "ok": false, (key): stage, "error": error }),
    };
    let env = wf_bucket::cache::env_of(&shim);
    let expected = if tests.iter().any(|test| test["kind"] == "deployment-verification") {
        let verified = verified_projects(tests);
        crate::infrastructure::legs::expected_revisions(&verified.iter().map(String::as_str).collect::<Vec<_>>(), sha, root)
    } else { Vec::new() };
    if !expected.is_empty() {
        for e in &expected {
            wf_kit::wf_err!("wf: {stage}: {} should run {} ({})", e["app"].as_str().unwrap_or_default(), e["commit"].as_str().unwrap_or_default(), e["why"].as_str().unwrap_or_default());
        }
    }
    let mut kinds: Vec<Value> = Vec::new();
    let mut run = |kind: &str, target: &str, projects: Vec<String>, parallel: usize| {
        if projects.is_empty() {
            return;
        }
        wf_kit::wf_err!("wf: {stage}: {kind} in {}", projects.join(", "));
        let started = Instant::now();
        let ok = crate::infrastructure::nx::run_many(nx, root, scope, target, &projects, parallel, &env);
        kinds.push(json!({ "kind": kind, "target": target, "projects": projects, "verdict": if ok { "pass" } else { "fail" }, "durationS": (started.elapsed().as_secs_f64() * 10.0).round() / 10.0 }));
    };
    for ((kind, projects), targets) in exact_batches(tests) {
        let concurrency = if serial_kind(kind) { 1 } else { parallel };
        let stage = if kind == "deployment-verification" { "deployment-probe-build" } else { kind };
        run(stage, &targets.join(","), projects.into_iter().map(str::to_string).collect(), concurrency);
    }
    let prepared = wf_bucket::cache::finish(shim, i32::from(!kinds.iter().all(|k| k["verdict"] == "pass"))) == 0;
    if prepared {
        let by_app: Map<String, Value> = expected.iter().filter_map(|e| Some((e["app"].as_str()?.to_string(), e["commit"].clone()))).collect();
        let revisions = Value::Object(by_app).to_string();
        for test in tests.iter().filter(|test| test["kind"] == "deployment-verification") {
            let started = Instant::now();
            let result = super::deployment_probe::observe(root, test, &revisions);
            let verdict = if matches!(result, Ok(true)) { "pass" } else { "fail" };
            kinds.push(json!({ "kind": "deployment-verification", "target": test["nxTask"], "projects": [test["deploymentOwner"]], "verdict": verdict, "durationS": started.elapsed().as_secs_f64(), "error": result.err() }));
        }
    }
    let ok = prepared && kinds.iter().all(|kind| kind["verdict"] == "pass");
    let mut summary = json!({ "ok": ok, (key): stage, "kinds": kinds });
    if !expected.is_empty() {
        summary["expectedRevisions"] = json!(expected);
    }
    summary
}

fn exact_batches(tests: &[Value]) -> BTreeMap<(&str, Vec<&str>), Vec<&str>> {
    let mut by_target = BTreeMap::<_, std::collections::BTreeSet<_>>::new();
    for test in tests {
        let kind = test["kind"].as_str().expect("a planned test has a kind");
        let (project, target) = test["nxTask"].as_str().and_then(|id| id.split_once(':')).expect("a pinned task has a project and target");
        by_target.entry((kind, target)).or_default().insert(project);
    }
    let mut batches = BTreeMap::<_, Vec<_>>::new();
    for ((kind, target), projects) in by_target {
        batches.entry((kind, projects.into_iter().collect())).or_default().push(target);
    }
    batches
}

/// An e2e lane: a focused test whose script, test data, features (with what they import) and app shell hash the
/// same as an earlier pass is replayed with that pass's runs (bundles included); the others run one after another.
/// `--probe` only says which would run, so the job boots the device only for them. Run flags (`-- --update-goldens`) and an
/// `E2E-Fresh: <platform>` (or `all`) trailer on the commit always run fresh: the trailer buys repeated CI measurements. A fresh run
/// hands the tests a nonce they hash (`WF_E2E_FRESH`), so they miss and run while Nx and the shared build cache stay on.
fn run_e2e_lane(nx: &Path, root: &Path, scope: RunScope<'_>, platform: &str, names: &[String], rest: &[String]) -> i32 {
    let stage = scope.label();
    let key = scope.label_key();
    let split = rest.iter().position(|a| a == "--").unwrap_or(rest.len());
    let (own, flags) = (&rest[..split], rest.get(split + 1..).unwrap_or_default());
    let value = |key: &str| own.iter().position(|a| a == key).and_then(|i| own.get(i + 1)).cloned();
    if names.is_empty() {
        println!("{}", json!({ "ok": true, (key): stage, "units": [], "ran": [], "cached": [], "note": "the plan has no selected tests" }));
        return 0;
    }
    let sha = value("--sha").unwrap_or_else(tq::head_sha);
    let trailer = tq::git(&["log", "-1", "--format=%(trailers:key=E2E-Fresh,valueonly)", &sha]).unwrap_or_default();
    let benchmark = matches!(platform, "ios" | "android") && tq::git(&["log", "-1", "--format=%(trailers:key=Native-Samples,valueonly)", &sha]).is_some_and(|v| v.trim() == "3");
    let fresh = benchmark || !flags.is_empty() || own.iter().any(|a| a == "--fresh") || trailer.lines().map(str::trim).any(|v| v == platform || v == "all");
    let shim = match wf_bucket::cache::Shim::start(root, lane_cache_scope()) {
        Ok(shim) => shim,
        Err(error) => { println!("{}", json!({ "ok": false, (key): stage, "error": error })); return 1; }
    };
    let shim_env = wf_bucket::cache::env_of(&shim);
    // a native test is keyed by the commit whose update it loads: Nx must hash the probe with the commit the run will carry
    let probe_env: Vec<(&str, String)> = shim_env.iter().cloned().chain([("WF_E2E_SHA", sha.clone())]).collect();
    let misses = if !fresh {
        match crate::infrastructure::nx::e2e_misses(nx, root, platform, names, &probe_env) {
            Ok(m) => m,
            Err(e) => {
                println!("{}", json!({ "ok": false, (key): stage, "error": e }));
                return 1;
            }
        }
    } else {
        names.to_vec()
    };
    let hits: Vec<&String> = names.iter().filter(|n| !misses.contains(n)).collect();
    if own.iter().any(|a| a == "--probe") {
        let ids: Vec<String> = misses.iter().map(|t| format!("e2e-{t}:e2e-{platform}")).collect();
        let why = if fresh || ids.is_empty() { Value::Null } else { wf_bucket::nx_why::probe(root, &ids) };
        let code = wf_bucket::cache::finish(shim, 0);
        println!("{}", json!({ "ok": code == 0, (key): stage, "fresh": fresh, "ran": misses, "cached": hits, "why": why }));
        return code;
    }
    let out = value("--out").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(".agents/tmp/device-runs").join(&sha[..sha.len().min(9)]));
    let out = if out.is_absolute() { out } else { root.join(out) };
    let _ = std::fs::create_dir_all(&out);
    // each test's own run is this wf; WF_E2E_BIN already set (a test's double) is kept
    let me = std::env::var("WF_E2E_BIN").ok().or_else(|| std::env::current_exe().ok().map(|p| p.display().to_string())).unwrap_or_default();
    let mut env = vec![("WF_E2E_BIN", me), ("WF_E2E_SHA", sha.clone()), ("WF_E2E_OUT", out.display().to_string()), ("WF_E2E_STATE", out.join("warm.json").display().to_string()), ("WF_E2E_FLAGS", flags.join(" "))];
    env.push(("WF_CI_LANE", stage.to_string()));
    if fresh {
        let nonce = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
        env.push(("WF_E2E_FRESH", format!("{nonce}-{}", std::process::id())));
    }
    env.extend(shim_env);
    let projects: Vec<String> = names.iter().map(|t| format!("e2e-{t}")).collect();
    crate::infrastructure::nx::run_many(nx, root, scope, &format!("e2e-{platform}"), &projects, 1, &env);
    let mut units: Vec<Value> = Vec::new();
    let mut warms: Vec<Value> = Vec::new();
    let mut ok = true;
    for name in names {
        let ran = misses.contains(name);
        let s = crate::infrastructure::nx::e2e_summary(root, &out, platform, name, ran);
        ok &= s["ok"] == true;
        let mine: Vec<Value> = s["units"].as_array().cloned().unwrap_or_default().into_iter().map(|mut u| {
            u["cached"] = json!(!ran);
            u
        }).collect();
        println!("{}", json!({ "test": name, "platform": platform, "cached": !ran, "ok": s["ok"], "units": mine.len(), "fromSha": s["sha"], "note": s["note"] }));
        units.extend(mine);
        warms.extend(s["warms"].as_array().cloned().unwrap_or_default());
    }
    ok = wf_bucket::cache::finish(shim, i32::from(!ok)) == 0;
    let summary = json!({ "ok": ok, (key): stage, "sha": sha, "fresh": fresh, "out": out.display().to_string(), "cached": hits, "ran": misses, "units": units, "warms": warms });
    let _ = std::fs::write(out.join("summary.json"), serde_json::to_string_pretty(&summary).unwrap_or_default());
    println!("{summary}");
    i32::from(!ok)
}

#[cfg(test)]
mod tests {
    #[test]
    fn given_a_browser_runbook_when_only_tests_or_docs_change_then_it_is_not_planned_and_a_source_change_plans_it() {
        // Given a focused browser runbook
        let test = crate::infrastructure::e2e_tests::E2eTest { name: "tamil-writing".into(), script: Some("e2e/tamil-writing.lua".into()), platform: "browser".into(), against: "export".into(), timeout_s: None, units: vec![], focus: true, deal_units: false };
        let changed = |files: &[&str]| super::e2e_reasons(&test, &super::Scope::Changed(files.iter().map(|f| f.to_string()).collect()));
        // When only a CLI's tests or a doc change, Then it is left out
        assert!(changed(&["clis/pipeline/tests/nx_contract_support/nx_cache.rs", "docs/plans/x.md"]).is_none());
        // When the app, its runbook or the planner's source changes, Then it is planned
        assert!(changed(&["frontend/mla-tamagui/features/tamil-writing/src/ui/a.tsx"]).is_some());
        assert!(changed(&["e2e/tamil-writing.lua"]).is_some());
        assert!(changed(&["clis/pipeline/src/infrastructure/legs.rs"]).is_some());
        assert!(changed(&["backend/svc/main.ts", "README.md"]).is_some());
    }

    #[test]
    fn given_a_crate_when_a_test_or_doc_changes_then_dependents_are_not_moved_and_a_source_change_moves_them() {
        assert!(!super::moves_dependents("clis/pipeline", "clis/pipeline/tests/flow/a.rs"));
        assert!(!super::moves_dependents("clis/pipeline", "clis/pipeline/README.md"));
        assert!(super::moves_dependents("clis/pipeline", "clis/pipeline/src/lib.rs"));
        assert!(super::moves_dependents("clis/pipeline", "clis/pipeline/Cargo.toml"));
    }

    #[test]
    fn given_an_oversized_unit_when_dealt_then_it_is_reported_without_a_shard_of_its_own_and_strict_rejects_it() {
        // Given a Rust flow lane with one unit over the target and one under it
        let tests = [
            json!({"lane": "rust-flow", "kind": "contract", "nxTask": "crate-pipeline:cargo-contract-nx_cache", "unit": "crate-pipeline/nx_cache"}),
            json!({"lane": "rust-flow", "kind": "flow", "nxTask": "crate-deploy:cargo-flow", "unit": "crate-deploy"}),
        ];
        let weights = super::Weights { units: [("crate-pipeline/nx_cache".to_string(), 492), ("crate-deploy".to_string(), 260)].into(), default: 1 };
        let plan = json!({"tests": tests});
        let rust = super::lane_entries(&plan, "rust-flow");
        // When dealt against a 300 s target, then 752 s of parallel work fills ceil(752 / 600) = 2 shards and the big unit is reported
        let c = super::deal_lane("rust-flow", &rust, &weights, 300, false, false).unwrap();
        assert_eq!((json!(c.units), c.oversized), (json!([["crate-pipeline/nx_cache"], ["crate-deploy"]]), vec!["crate-pipeline/nx_cache (492 s)".to_string()]));
        // Then strict mode fails on it, and a lane with no live unit needs no shard
        assert!(super::deal_lane("rust-flow", &rust, &weights, 300, true, false).unwrap_err().contains("split the unit"));
        assert!(super::deal_lane("node-flow", &super::lane_entries(&plan, "node-flow"), &weights, 300, true, false).unwrap().units.is_empty());
        // And four big units take ceil(1207 / 300) = 5 machines' worth of work but never more shards than units
        let four: Vec<_> = ["a", "b", "c", "d"].iter().map(|c| json!({"crate": c, "kind": "flow"})).collect();
        let big = super::Weights { units: [("crate-a".to_string(), 457), ("crate-b".to_string(), 250), ("crate-c".to_string(), 250), ("crate-d".to_string(), 250)].into(), default: 1 };
        assert_eq!(super::deal_lane("rust-flow", &four, &big, 150, false, false).unwrap().units.len(), 4);
    }

    #[test]
    fn given_many_unmeasured_units_when_dealt_then_they_are_priced_at_the_default_and_share_a_few_shards() {
        // Given 41 node flow units with no measured weight and a lane default of 17 s (run 50437412443 gave each its own shard)
        let tests: Vec<_> = (0..41).map(|i| json!({"unit": format!("app/test:flow:{i:02}"), "kind": "flow"})).collect();
        let weights = super::Weights { units: Default::default(), default: 17 };
        // When dealt against the 150 s target
        let deal = super::deal_lane("node-flow", &tests, &weights, super::SHARD_TARGET_S, false, false).unwrap();
        // Then 697 s of parallel work fills ceil(697 / 300) = 3 shards and every unit is listed as unmeasured
        assert_eq!((deal.units.len(), deal.unmeasured.len()), (3, 41));
        assert_eq!(deal.units.iter().map(Vec::len).sum::<usize>(), 41);
    }

    #[test]
    fn given_serial_and_parallel_kinds_when_dealt_then_only_the_parallel_lane_packs_two_targets_of_work_per_shard() {
        // Given three measured units of 80 s and one new unit priced at the 80 s default
        let of = |kind: &str| -> Vec<serde_json::Value> { ["a", "b", "c", "new"].into_iter().map(|unit| json!({"unit": unit, "kind": kind})).collect() };
        let weights = super::Weights { units: ["a", "b", "c"].into_iter().map(|key| (key.to_string(), 80)).collect(), default: 80 };
        // When an integration lane (one task at a time) is dealt, then 320 s takes ceil(320 / 150) = 3 shards
        let serial = super::deal_lane("integration", &of("integration"), &weights, 150, false, false).unwrap();
        assert_eq!((json!(serial.units), serial.unmeasured), (json!([["a", "new"], ["b"], ["c"]]), vec!["new".to_string()]));
        // When a flow lane (four at a time) is dealt, then it takes ceil(320 / 300) = 2
        assert_eq!(json!(super::deal_lane("rust-flow", &of("flow"), &weights, 150, false, false).unwrap().units), json!([["a", "c"], ["b", "new"]]));
        // And the emulator constraint keeps every unit on one device shard
        let device = super::deal_lane("android-priority", &of("e2e"), &weights, 150, false, true).unwrap();
        assert_eq!(json!(device.units), json!([["a", "b", "c", "new"]]));
    }

    #[test]
    fn given_multiple_tasks_per_unit_when_a_lane_is_dealt_then_its_shards_cover_each_unit_once() {
        // Given shared units, an unmeasured unit and a range of measured costs
        let tests: Vec<_> = ["a", "b", "a", "c", "d", "new"].into_iter().map(|unit| json!({"unit": unit})).collect();
        let weights = super::Weights { units: [("a", 40), ("b", 80), ("c", 120), ("d", 160)].into_iter().map(|(unit, cost)| (unit.to_string(), cost)).collect(), default: 1 };
        for target in [50, 150, 500] {
            // When the lane is dealt, then its shards contain every unit once
            let deal = super::deal_lane("integration", &tests, &weights, target, false, false).unwrap();
            let mut units: Vec<String> = deal.units.into_iter().flatten().collect();
            units.sort();
            assert_eq!(units, ["a", "b", "c", "d", "new"], "target {target} seconds");
        }
    }

    fn dealt(stage: &str, names: &[&str]) -> (Vec<String>, Vec<String>) {
        use super::{shard_names, Weights};
        let names: Vec<String> = names.iter().map(|n| n.to_string()).collect();
        let weights = Weights::of_lanes(&[stage]);
        let sorted = |mut v: Vec<String>| {
            v.sort();
            v
        };
        (sorted(shard_names(&names, 1, 2, &weights)), sorted(shard_names(&names, 2, 2, &weights)))
    }

    #[test]
    fn given_the_android_tests_when_dealt_to_two_shards_then_every_test_is_on_exactly_one_and_the_two_shards_carry_about_the_same_seconds() {
        // Given the seven focused android tests
        let names = ["voice-edit", "editor-typing", "stubbed-run-local", "tamil-writing", "local-run", "review-sheet-keyboard", "pyodide-spike"];

        // When they are dealt over the stage's weights
        let (one, two) = dealt("android", &names);

        // Then the longest test and the light ones are on shard 1 (221 s) and the next two on shard 2 (217 s): tamil-writing runs first, beside editor-typing, because after
        // the light tests (stubbed-run-local, local-run) on one phone its first request to the stub never arrived and it failed on every hosted run of the 21 Nov re-deal
        assert_eq!(one, ["local-run", "pyodide-spike", "review-sheet-keyboard", "stubbed-run-local", "voice-edit"]);
        assert_eq!(two, ["editor-typing", "tamil-writing"]);
    }

    #[test]
    fn given_the_browser_tests_when_dealt_to_two_shards_then_every_test_is_on_exactly_one_and_the_slowest_two_are_apart() {
        // Given the focused browser tests
        let names = ["voice-edit", "editor-typing", "tamil-writing", "app-routes", "pyodide-spike", "local-run", "review-sheet-keyboard"];

        // When they are dealt over the stage's weights
        let (one, two) = dealt("browser", &names);

        // Then each test is on one shard and voice-edit and editor-typing are on different shards
        let mut all: Vec<String> = one.iter().chain(&two).cloned().collect();
        all.sort();
        assert_eq!(all, ["app-routes", "editor-typing", "local-run", "pyodide-spike", "review-sheet-keyboard", "tamil-writing", "voice-edit"]);
        assert_ne!(one.contains(&"voice-edit".to_string()), one.contains(&"editor-typing".to_string()));
        assert_eq!((one.len(), two.len()), (4, 3));
    }

    #[test]
    fn given_a_plan_of_all_areas_when_one_area_is_kept_then_only_its_tests_stay_and_an_e2e_test_with_no_directory_stays() {
        use super::retain_area;
        // Given tests of the app, the root workspace, a cli crate, a backend crate and a library, and an e2e test
        let mut plan = json!({"tasks": [
            {"package": "mla-tamagui", "dir": "frontend/mla-tamagui"}, {"package": "root", "dir": "."},
            {"crate": "pipeline", "dir": "clis/pipeline"}, {"crate": "rca", "dir": "backend/remote-chat-agent/service"}, {"crate": "agent-api-hosted", "dir": "libraries/agent-api/agent-api-hosted"},
            {"name": "e2e-thing"}]});

        // When each area is kept in a copy of the plan
        let names = |area: &str| {
            let mut copy = plan.clone();
            retain_area(&mut copy, area);
            copy["tasks"].as_array().unwrap().iter().map(|t| t["package"].as_str().or(t["crate"].as_str()).or(t["name"].as_str()).unwrap().to_string()).collect::<Vec<_>>()
        };

        // Then the app and the root are mobile, the clis are cli, the rest is backend, and every area keeps the test with no directory
        assert_eq!(names("mobile"), ["mla-tamagui", "root", "e2e-thing"]);
        assert_eq!(names("cli"), ["pipeline", "e2e-thing"]);
        assert_eq!(names("backend"), ["rca", "agent-api-hosted", "e2e-thing"]);
        retain_area(&mut plan, "cli");
        assert_eq!(plan["tasks"].as_array().unwrap().len(), 2);
    }

    use super::{contract_selected, deployed_verification_entries, compare_selected, shapes_the_nx_graph, verified_projects, Scope};
    use serde_json::json;

    #[test]
    fn given_a_deployment_probe_when_its_service_changes_then_the_plan_names_its_build_and_owner() {
        // Given a source-owned probe whose Nx build project differs from its service package
        let graph = json!({"graph": {"nodes": {"crate-svc": {"data": {"targets": {
            "cargo-build-deployment-probe-svc": {"metadata": {"deploymentProbe": {"crate": "svc", "dir": "backend/svc/service", "owner": "@app/svc"}}}
        }}}}}});
        // When the service package changes, Then the plan prepares the crate's probe and checks the package's revision
        let selected = std::collections::BTreeMap::from([("@app/svc".to_string(), "changed")]);
        let entries = deployed_verification_entries(&graph, &selected).unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0]["project"], "crate-svc");
        assert_eq!(entries[0]["target"], "cargo-build-deployment-probe-svc");
        assert_eq!(verified_projects(&entries), ["@app/svc"]);
        assert!(deployed_verification_entries(&graph, &std::collections::BTreeMap::new()).unwrap().is_empty());
    }

    #[test]
    fn the_files_that_shape_the_nx_graph_are_its_config_plugins_test_headers_and_manifests() {
        for f in ["nx.json", ".nxignore", "tsconfig.base.json", "tooling/nx/lua.ts", "e2e/voice-edit.lua", "frontend/mla-tamagui/features/settings/package.json", "frontend/mla-tamagui/features/leetcode/project.json", "backend/Cargo.toml"] {
            assert!(shapes_the_nx_graph(f), "{f}");
        }
        for f in ["docs/plan.md", "tsconfig.json", "clis/wf/src/main.rs", "e2e/README.md", "frontend/mla-tamagui/app/_layout.tsx"] {
            assert!(!shapes_the_nx_graph(f), "{f}");
        }
    }

    fn changed(files: &[&str]) -> Scope {
        Scope::Changed(files.iter().map(|f| f.to_string()).collect())
    }

    #[test]
    fn given_a_change_to_modules_that_do_not_touch_nx_when_planned_then_the_nx_contract_suite_is_left_out_and_a_change_to_the_ones_that_do_runs_it() {
        let dir = "clis/pipeline";
        assert!(!contract_selected(&changed(&["clis/pipeline/src/infrastructure/ci_comment.rs", "clis/pipeline/src/infrastructure/help/wf__ci.txt", "clis/pipeline/tests/flow/ci_comment.rs"]), "changed", dir));
        assert!(contract_selected(&changed(&["clis/pipeline/src/infrastructure/ci_comment.rs", "clis/pipeline/src/infrastructure/nx.rs"]), "changed", dir));
        assert!(contract_selected(&changed(&["clis/pipeline/src/infrastructure/test_plan.rs"]), "changed", dir));
        assert!(contract_selected(&changed(&["clis/pipeline/tests/nx_contract_support/nx_cache.rs"]), "changed", dir));
        assert!(contract_selected(&changed(&["clis/pipeline/tests/nx_contract/testing/nx_hash.rs"]), "changed", dir));
        assert!(contract_selected(&changed(&["clis/pipeline/tests/nx_contract/testing/nx_flow_plan.rs"]), "changed", dir));
        assert!(contract_selected(&changed(&["clis/pipeline/Cargo.toml"]), "changed", dir), "a manifest moves what the suite builds");
        for other in ["clis/pipeline/src/infrastructure/legs.rs", "clis/pipeline/src/infrastructure/image_hash.rs", "clis/pipeline/src/brand_new_module.rs", "clis/pipeline/tests/flow/pipeline.rs"] {
            assert!(!contract_selected(&changed(&[other]), "changed", dir), "{other} does not touch Nx");
        }
    }

    #[test]
    fn given_a_crate_reached_by_a_dependency_the_graph_or_a_full_plan_when_planned_then_the_nx_contract_suite_runs() {
        let report_only = changed(&["clis/pipeline/src/infrastructure/ci_comment.rs"]);
        assert!(contract_selected(&report_only, "depends on wf-bucket (cargo)", "clis/pipeline"));
        assert!(contract_selected(&report_only, "the Nx graph or its inputs changed (the cache's contract suite)", "clis/pipeline"));
        assert!(contract_selected(&Scope::All, "all", "clis/pipeline"));
    }

    #[test]
    fn given_a_crate_changed_itself_or_a_full_plan_when_planned_then_its_compare_tests_run_and_through_a_dependency_or_the_graph_they_do_not() {
        let own = changed(&["clis/rca/src/lib.rs"]);
        assert!(compare_selected(&own, "changed", "clis/rca"));
        assert!(compare_selected(&Scope::All, "all", "clis/rca"));
        assert!(!compare_selected(&changed(&["clis/wf-tailnet/src/host_summary.rs"]), "changed", "clis/rca"), "another crate's file is not the crate's own change");
        assert!(!compare_selected(&own, "depends on wf-tailnet (cargo)", "clis/rca"));
        assert!(!compare_selected(&own, "the Nx graph or its inputs changed (the cache's contract suite)", "clis/rca"));
    }
}

#[cfg(test)]
mod shard_tests {
    use super::*;

    const INTEGRATION_UNITS: [&str; 30] = [
        "@app/leetcode-auth-cookie-capture", "@app/leetcode-backend", "@app/remote-chat-agent", "@backend/reporting-service", "@backend/vm-ops-api", "@lib/logging",
        "crate-agent-api-attachments", "crate-agent-api-proto", "crate-knowledge", "crate-orca-serve", "crate-orca-serve/replay-orca-core", "crate-orca-serve/replay-orca-map-accounts",
        "crate-orca-serve/replay-orca-map-agent", "crate-orca-serve/replay-orca-map-git", "crate-orca-serve/replay-orca-map-hosted", "crate-orca-serve/replay-orca-map-mobile",
        "crate-orca-serve/replay-orca-map-schedules", "crate-orca-serve/replay-orca-map-settings", "crate-orca-serve/replay-orca-map-state", "crate-orca-serve/replay-orca-map-terminal",
        "crate-orca-serve/replay-orca-map-workspace", "crate-t3-serve", "crate-t3-serve/replay-t3-core-attachments", "crate-t3-serve/replay-t3-core-core",
        "crate-t3-serve/replay-t3-core-preview", "crate-t3-serve/replay-t3-core-pull_requests", "crate-t3-serve/replay-t3-core-schedules", "crate-t3-serve/replay-t3-core-terminal",
        "crate-t3-serve/replay-t3-core-vcs", "crate-t3-serve/replay-t3-core-workspace",
    ];

    fn keys() -> Vec<String> {
        let mut keys: Vec<String> = INTEGRATION_UNITS.iter().map(|k| k.to_string()).collect();
        keys.sort();
        keys
    }

    fn loads(keys: &[String], at: &[usize], count: usize, weights: &Weights) -> Vec<u64> {
        let mut load = vec![0u64; count];
        keys.iter().zip(at).for_each(|(k, s)| load[*s] += weights.cost(k));
        load
    }

    #[test]
    fn given_the_cli_e2e_units_and_their_weights_when_dealt_to_three_shards_then_every_unit_is_on_one_shard_and_the_busiest_is_within_the_bound_of_the_best_possible() {
        // Given the cli-e2e stage's committed weights and a plan of its crates
        let w = Weights::of_lanes(&["cli-e2e"]);
        let keys: Vec<String> = w.units.keys().cloned().collect();
        assert!(keys.len() >= 3, "the cli-e2e stage has measured units");
        // When they are dealt to three shards
        let at = assign(&keys, 3, &w);
        // Then the busiest shard holds no more than the heaviest unit or an even share plus one more unit's worth (LPT)
        let load = loads(&keys, &at, 3, &w);
        let costs: Vec<u64> = keys.iter().map(|k| w.cost(k)).collect();
        let best = costs.iter().copied().max().unwrap().max(costs.iter().sum::<u64>().div_ceil(3));
        assert!(*load.iter().max().unwrap() * 3 <= best * 4, "{load:?} against {best}");
        assert_eq!(at.len(), keys.len());
    }

    #[test]
    fn given_the_integration_units_and_their_weights_when_dealt_to_six_shards_then_the_busiest_shard_costs_far_less_than_the_name_order_deal_and_the_split_is_the_same_every_time() {
        // Given the integration stage's units and the committed weights
        let (keys, weights) = (keys(), Weights::of_lanes(&["integration"]));
        // When they are dealt longest first, and in the order of their names as the old deal did, to six shards
        let weighted = assign(&keys, 6, &weights);
        let by_name: Vec<usize> = (0..keys.len()).map(|i| i % 6).collect();
        let (busiest, old_busiest) = (*loads(&keys, &weighted, 6, &weights).iter().max().unwrap(), *loads(&keys, &by_name, 6, &weights).iter().max().unwrap());
        // Then the busiest shard is no worse than the name-order deal's and within 4/3 of the least any deal could do (the heaviest unit, or an even share), whatever the
        // weights are, and a second deal is the same one
        let costs: Vec<u64> = keys.iter().map(|k| weights.cost(k)).collect();
        let (total, heaviest) = (costs.iter().sum::<u64>(), costs.iter().copied().max().unwrap_or(0));
        let best_possible = heaviest.max(total.div_ceil(6));
        assert!(busiest <= old_busiest, "{busiest} against {old_busiest}");
        assert!(busiest * 3 <= best_possible * 4, "{busiest} against the least possible {best_possible}");
        assert_eq!(assign(&keys, 6, &weights), weighted);
    }

    #[test]
    fn given_units_that_cost_the_same_when_dealt_then_it_is_the_name_order_deal_and_a_unit_with_no_weight_costs_the_stage_default() {
        // Given units with no weight of their own and a default of 10, and one that costs 25
        let weights = Weights { units: [("b".to_string(), 25)].into(), default: 10 };
        let keys: Vec<String> = ["a", "b", "c", "d", "e"].iter().map(|k| k.to_string()).collect();
        // When they are dealt to two shards
        let at = assign(&keys, 2, &weights);
        // Then the dear one is alone on a shard with the units after it that fit, and the rest follow in name order onto the lighter shard
        assert_eq!(at, [1, 0, 1, 1, 0], "{at:?}");
        // And a stage with no entry has a default of 1, so every unit costs the same and the deal is the name order
        let none = Weights::of_lanes(&["no-such-lane"]);
        assert_eq!((none.default, assign(&keys, 2, &none)), (1, vec![0, 1, 0, 1, 0]));
    }

    #[test]
    fn given_the_flow_entries_of_a_grouped_crate_when_keyed_then_a_group_is_its_own_unit_and_the_rest_is_the_crate() {
        // Given the rest and a group of a crate, and a package's flow entry
        let rest = json!({"kind": "contract", "crate": "c"});
        let group = json!({"kind": "contract", "crate": "c", "group": "g"});
        // When they are keyed
        // Then the group has its own key, the rest is the crate, and a package stays the package
        assert_eq!((unit_key(&rest), unit_key(&group), unit_key(&json!({"kind": "flow", "package": "@a/x"}))), ("crate-c".to_string(), "crate-c/g".to_string(), "@a/x".to_string()));
    }

    #[test]
    fn given_weights_with_group_keys_for_a_flow_stage_when_read_then_the_group_cost_is_its_own_not_the_default() {
        // Given the committed flow weights
        let w = Weights::of_lanes(&["rust-flow", "node-flow"]);
        // When the group keys of crate-pipeline are costed
        // Then each has a listed weight and the crate key is the rest's
        assert!(w.cost("crate-pipeline/nx_cache") != w.default && w.cost("crate-pipeline/nx_crates") != w.default);
        assert!(w.cost("crate-pipeline") < w.cost("crate-pipeline/nx_cache"));
    }

    #[test]
    fn given_paths_when_inert_then_docs_markdown_agent_config_and_crate_tests_move_no_test() {
        // Given a docs page, a markdown file, agent config and a crate's test file, and a source file
        // When each is asked whether it is inert
        // Then only the first four are, so a change of them alone leaves the workspace root out of scope
        assert!(["docs/solutions/ci/x.md", "README.md", ".agents/config/a.json", ".claude/rules/r.md", "clis/pipeline/tests/flow/a.rs"].iter().all(|p| super::inert_path(p)));
        assert!(!super::inert_path("clis/pipeline/src/lib.rs") && !super::inert_path("package.json"));
    }
}
