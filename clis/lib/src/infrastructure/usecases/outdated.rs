use crate::domain::libraries::Catalog;
use crate::domain::ports::{Checkout, Failure, IndexSource};
use crate::infrastructure::usecases::status;
use semver::{Version, VersionReq};
use serde_json::{json, Value};

/// The `[package] version` of the manifest at `<dir>/Cargo.toml` among the checkout's manifests.
fn manifest_version(manifests: &[(String, String)], dir: &str) -> Option<String> {
    let (_, text) = manifests.iter().find(|(path, _)| path.strip_suffix("/Cargo.toml").unwrap_or("") == dir)?;
    let doc: toml::Table = text.parse().ok()?;
    doc.get("package")?.get("version")?.as_str().map(str::to_string)
}

/// Every `version = "<req>", registry = "<alias>"` a manifest outside the library declares for it.
fn requirements(manifests: &[(String, String)], name: &str, own: &str, latest: Option<&str>) -> Vec<Value> {
    let latest = latest.and_then(|v| Version::parse(v).ok());
    let mut rows = Vec::new();
    for (path, text) in manifests {
        let dir = path.strip_suffix("Cargo.toml").unwrap_or("").trim_end_matches('/');
        if dir == own || dir.starts_with(&format!("{own}/")) {
            continue;
        }
        let Ok(doc) = text.parse::<toml::Table>() else { continue };
        let mut tables: Vec<&toml::Table> = ["dependencies", "dev-dependencies", "build-dependencies"].iter().filter_map(|k| doc.get(*k)?.as_table()).collect();
        tables.extend(doc.get("workspace").and_then(|w| w.get("dependencies")).and_then(|d| d.as_table()));
        for table in tables {
            for (key, spec) in table {
                let real = spec.get("package").and_then(|p| p.as_str()).unwrap_or(key);
                let (Some(req), true) = (spec.get("version").and_then(|v| v.as_str()), real == name && spec.get("registry").is_some()) else { continue };
                let matches = latest.as_ref().map(|v| VersionReq::parse(req).is_ok_and(|r| r.matches(v)));
                rows.push(json!({ "manifest": path, "req": req, "matchesLatest": matches }));
            }
        }
    }
    rows
}

/// Per library: its manifest version, the latest release, and the consumers that pin or require something older. Third-party dependencies are not
/// looked up: that needs a crates.io index query per crate (`cargo outdated`), which is not cheap and not read here.
pub fn outdated(catalog: &Catalog, checkout: &dyn Checkout, source: Option<&dyn IndexSource>) -> Result<Value, Failure> {
    let report = status::status(catalog, checkout, source)?;
    let manifests = checkout.files("Cargo.toml")?;
    let mut lagging = 0;
    let mut mismatched = 0;
    let libraries: Vec<Value> = report["libraries"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|library| {
            let name = library["name"].as_str().unwrap_or("");
            let path = library["path"].as_str().unwrap_or("");
            let latest = library["latest"].as_str();
            let manifest = manifest_version(&manifests, path);
            let behind: Vec<Value> = library["pins"].as_array().into_iter().flatten().filter(|p| p["behind"].as_u64().is_some_and(|n| n > 0)).map(|p| json!({ "service": p["service"], "pinned": p["version"], "behind": p["behind"] })).collect();
            let required = requirements(&manifests, name, path, latest);
            let below = required.iter().any(|r| r["matchesLatest"] == false);
            let matches = latest.is_none() || manifest.as_deref() == latest;
            lagging += usize::from(!behind.is_empty() || below);
            mismatched += usize::from(!matches);
            json!({ "name": name, "manifest": manifest, "latest": latest, "manifestMatchesLatest": matches, "pinnedBelowLatest": behind, "requirements": required, "note": library["note"] })
        })
        .collect();
    let third_party = "not checked: a crates.io lookup per dependency is not cheap; run `cargo outdated` (or `cargo search <name>`) in a library's workspace";
    Ok(json!({
        "ok": report["ok"], "error": report["error"],
        "summary": { "libraries": libraries.len(), "withLaggingConsumers": lagging, "manifestMismatches": mismatched },
        "libraries": libraries,
        "thirdParty": { "checked": false, "note": third_party },
    }))
}
