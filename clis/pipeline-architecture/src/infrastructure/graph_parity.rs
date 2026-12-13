//! `wf check --graph-parity`: the crate edges the Cargo manifests declare equal the crate edges of the Nx project graph.
//! Two readers of the same manifests (the Rust checks and the Nx plugin `tooling/nx/rust.js`) must agree, or an affected set and a check
//! see different repositories. The Nx side is `nx graph --file`, passed in or run here.

use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::time::Duration;

pub struct Report {
    pub json: Value,
    pub findings: Vec<String>,
}

type Edges = BTreeMap<String, BTreeSet<String>>;

/// The Nx project that owns a directory: the deepest project root holding it (a crate inside a pnpm package is that package's files).
fn owner(roots: &BTreeMap<String, String>, dir: &str) -> Option<String> {
    roots.iter().filter(|(root, _)| dir == root.as_str() || dir.starts_with(&format!("{root}/"))).max_by_key(|(root, _)| root.len()).map(|(_, name)| name.clone())
}

/// Every project of an `nx graph --file` document by root (the cargo workspace projects hold no crate files) and its edges by name.
pub fn nx_projects(doc: &Value) -> (BTreeMap<String, String>, Edges) {
    let nodes = doc["graph"]["nodes"].as_object().cloned().unwrap_or_default();
    let roots = nodes.iter().filter(|(name, _)| !name.starts_with("cargo-")).filter_map(|(name, n)| Some((n["data"]["root"].as_str()?.to_string(), name.clone()))).collect();
    let edges = nodes
        .keys()
        .map(|name| (name.clone(), doc["graph"]["dependencies"][name.as_str()].as_array().into_iter().flatten().filter_map(|e| e["target"].as_str()).map(str::to_string).collect()))
        .collect();
    (roots, edges)
}

/// The manifests' path edges lifted to the owning projects, a project's own crates dropped.
pub fn lift(manifests: &Edges, roots: &BTreeMap<String, String>) -> Edges {
    let mut out = Edges::new();
    for (dir, targets) in manifests {
        let Some(from) = owner(roots, dir) else { continue };
        for to in targets.iter().filter_map(|t| owner(roots, t)).filter(|t| *t != from) {
            out.entry(from.clone()).or_default().insert(to);
        }
    }
    out
}

/// What differs, one line each: an edge a manifest declares that Nx lacks, or an edge between two crate projects that no manifest declares.
/// A crate that declares what its flow or integration tests read (`readers`) has the edges of those reads on top of its path dependencies.
pub fn compare(wanted: &Edges, nx: &Edges, readers: &BTreeSet<String>) -> Vec<String> {
    let mut out = Vec::new();
    for (from, targets) in wanted {
        let seen = nx.get(from);
        out.extend(targets.iter().filter(|t| !seen.is_some_and(|s| s.contains(*t))).map(|t| format!("{from} declares {t} in a manifest, the Nx graph has no edge")));
    }
    for (from, targets) in nx.iter().filter(|(from, _)| from.starts_with("crate-") && !readers.contains(*from)) {
        let declared = wanted.get(from);
        out.extend(targets.iter().filter(|t| t.starts_with("crate-") && !declared.is_some_and(|d| d.contains(*t))).map(|t| format!("{from} has an Nx edge to {t} that no manifest declares")));
    }
    out
}

fn nx_document(root: &Path, given: Option<&Path>) -> Result<Value, String> {
    let file = match given {
        Some(path) => path.to_path_buf(),
        None => {
            let out = std::env::temp_dir().join(format!("wf-nx-graph-{}.json", std::process::id()));
            let mut cmd = std::process::Command::new("pnpm");
            cmd.args(["exec", "nx", "graph", &format!("--file={}", out.display())]).current_dir(root);
            let ran = waits::output(&mut cmd, Duration::from_secs(180)).map_err(|e| format!("nx graph: {e}"))?;
            if !ran.status.success() {
                return Err(format!("nx graph failed: {}", String::from_utf8_lossy(&ran.stderr).trim().chars().take(300).collect::<String>()));
            }
            out
        }
    };
    let text = std::fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("{}: {e}", file.display()))
}

/// The crate projects whose manifest declares `[package.metadata.flow]` or `[package.metadata.integration]`.
fn readers(root: &Path, roots: &BTreeMap<String, String>) -> BTreeSet<String> {
    roots
        .iter()
        .filter(|(_, name)| name.starts_with("crate-"))
        .filter(|(dir, _)| std::fs::read_to_string(root.join(dir).join("Cargo.toml")).is_ok_and(|t| t.contains("[package.metadata.flow") || t.contains("[package.metadata.integration")))
        .map(|(_, name)| name.clone())
        .collect()
}

pub fn check(root: &Path, nx_graph: Option<&Path>) -> Report {
    let doc = match nx_document(root, nx_graph) {
        Ok(doc) => doc,
        Err(e) => return Report { json: json!({"violations": [e.clone()]}), findings: vec![e] },
    };
    let manifests = super::workspace_deps::edges(root);
    let (roots, nx) = nx_projects(&doc);
    let wanted = lift(&manifests, &roots);
    let readers = readers(root, &roots);
    let findings = compare(&wanted, &nx, &readers);
    let json = json!({"crates": manifests.len(), "edges": wanted.values().map(BTreeSet::len).sum::<usize>(), "projects": roots.len(), "violations": findings});
    Report { json, findings }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edges(list: &[(&str, &[&str])]) -> Edges {
        list.iter().map(|(d, t)| (d.to_string(), t.iter().map(|x| x.to_string()).collect())).collect()
    }

    fn doc() -> Value {
        json!({"graph": {"nodes": {
            "crate-a": {"data": {"root": "clis/a"}},
            "crate-b": {"data": {"root": "clis/b"}},
            "@app/web": {"data": {"root": "frontend/web"}},
            "cargo-clis": {"data": {"root": "clis"}}},
            "dependencies": {"crate-a": [{"target": "crate-b"}], "crate-b": [], "@app/web": []}}})
    }

    #[test]
    fn a_crate_inside_a_package_is_the_package_and_its_own_crates_are_no_edge() {
        // Given manifests where a crate of the web package needs crate a, and a needs b
        let (roots, _) = nx_projects(&doc());
        let manifests = edges(&[("frontend/web/native", &["clis/a"]), ("frontend/web/other", &["frontend/web/native"]), ("clis/a", &["clis/b"])]);

        // When the edges are lifted to the owning projects
        let lifted = lift(&manifests, &roots);

        // Then the package depends on a, a depends on b, and the package has no edge to itself
        assert_eq!(lifted, edges(&[("@app/web", &["crate-a"]), ("crate-a", &["crate-b"])]));
    }

    #[test]
    fn an_edge_only_one_side_has_is_named() {
        // Given a manifest edge Nx lacks and an Nx crate edge no manifest declares
        let wanted = edges(&[("crate-a", &["crate-b"]), ("@app/web", &["crate-a"])]);
        let nx = edges(&[("crate-a", &["crate-c"]), ("@app/web", &[])]);

        // When they are compared
        let found = compare(&wanted, &nx, &BTreeSet::new());

        // Then each is one finding
        assert_eq!(found, vec![
            "@app/web declares crate-a in a manifest, the Nx graph has no edge".to_string(),
            "crate-a declares crate-b in a manifest, the Nx graph has no edge".to_string(),
            "crate-a has an Nx edge to crate-c that no manifest declares".to_string(),
        ]);
    }

    #[test]
    fn equal_graphs_are_no_finding() {
        // Given the manifest edge a to b that Nx holds too, when compared, then nothing differs
        let (roots, nx) = nx_projects(&doc());
        let wanted = lift(&edges(&[("clis/a", &["clis/b"])]), &roots);
        assert!(compare(&wanted, &nx, &BTreeSet::new()).is_empty());
    }

    #[test]
    fn a_crate_that_declares_what_its_tests_read_may_have_the_edges_of_those_reads() {
        // Given an Nx edge from a to c that no manifest declares, once with a declaring its reads and once without
        let nx = edges(&[("crate-a", &["crate-c"])]);
        let readers: BTreeSet<String> = ["crate-a".to_string()].into();

        // When they are compared, Then only the crate without declared reads is a finding
        assert!(compare(&Edges::new(), &nx, &readers).is_empty());
        assert_eq!(compare(&Edges::new(), &nx, &BTreeSet::new()).len(), 1);
    }
}
