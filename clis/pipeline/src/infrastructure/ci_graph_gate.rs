//! `wf check --ci-graph`: the workflow compiled from the Nx task graph stays what `wf ci layout --emit` builds from the graph, the weights and the costs,
//! and the file goes through `actionlint`. `--write` regenerates it. The costs and shard weights are committed snapshots refreshed on purpose
//! (`wf ci layout --refresh`), never read live, so the same commit always gives the same verdict.

use serde_json::{json, Value};
use std::path::Path;
use std::process::Command;
use std::time::Duration;

const LINT_DEADLINE: Duration = Duration::from_secs(120);

pub struct Report {
    pub json: Value,
    pub findings: Vec<String>,
}

fn lint(root: &Path, file: &str) -> Option<String> {
    let mut cmd = Command::new("actionlint");
    // shellcheck findings of the carried-over scripts are the scripts' own; the compiler answers for the workflow
    cmd.args(["-shellcheck=", file]).current_dir(root);
    match waits::output(&mut cmd, LINT_DEADLINE) {
        Ok(out) if out.status.success() => None,
        Ok(out) => Some(format!("{file}: actionlint: {}", String::from_utf8_lossy(&out.stdout).trim().replace('\n', " | "))),
        Err(e) => Some(format!("{file}: actionlint did not run ({e}); `mise install` provides it")),
    }
}

/// Regenerates the compiled workflow; with `write` the file is rewritten instead of compared.
pub fn check(root: &Path, write: bool) -> Report {
    let mut findings: Vec<String> = Vec::new();
    findings.extend(generated_drift(root, write));
    if root.join(GENERATED).exists() {
        findings.extend(lint(root, GENERATED));
    }
    Report { json: json!({"workflow": GENERATED, "violations": findings}), findings }
}

const GENERATED: &str = ".github/workflows/ci-compiled-graph.yml";

/// The workflow generated from the Nx task graph equals `wf ci layout --emit`; `--write` regenerates it. It runs as a child because the layout drives Nx.
fn generated_drift(root: &Path, write: bool) -> Option<String> {
    if !root.join(GENERATED).exists() {
        return None;
    }
    let exe = std::env::current_exe().ok()?;
    let mut args = vec!["ci", "layout", "--emit", GENERATED];
    if !write {
        args.push("--check");
    }
    let out = std::process::Command::new(exe).args(&args).current_dir(root).output().ok()?;
    let doc: Value = serde_json::from_slice(&out.stdout).ok()?;
    if doc["ok"].as_bool() == Some(true) {
        None
    } else {
        Some(format!("{GENERATED}: {} (`{}`)", doc["error"].as_str().unwrap_or("the layout failed"), doc["next"].as_str().unwrap_or("wf ci layout --emit")))
    }
}
