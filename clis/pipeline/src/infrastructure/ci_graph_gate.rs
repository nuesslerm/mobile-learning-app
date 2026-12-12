//! `wf check --ci-graph` and `wf ci costs`: the compiled areas of CI stay what their spec says.
//! Each area of `data/ci-graph-areas.json` is regenerated in memory and compared with its workflow file, the file goes through `actionlint`, and the
//! simulated critical path must stay inside the area's budget. Job costs come from the committed snapshot `data/ci-graph-costs.json`, refreshed on
//! purpose by `wf ci costs --refresh`, never read live, so the same commit always gives the same verdict.

use super::ci_emit::{workflow, yaml};
use super::ci_layout::{makespan, Job};
use serde_json::{json, Map, Value};
use std::path::Path;
use std::process::Command;
use std::time::Duration;
use wf_kit::args::{parse_spec, Positional, Spec};

const AREAS: &str = "clis/pipeline/data/ci-graph-areas.json";
const COSTS: &str = "clis/pipeline/data/ci-graph-costs.json";
const LINT_DEADLINE: Duration = Duration::from_secs(120);

pub struct Report {
    pub json: Value,
    pub findings: Vec<String>,
}

fn read(root: &Path, rel: &str) -> Result<Value, String> {
    let text = std::fs::read_to_string(root.join(rel)).map_err(|e| format!("{rel}: {e}"))?;
    serde_json::from_str(&text).map_err(|e| format!("{rel}: {e}"))
}

fn areas(root: &Path) -> Result<Value, String> {
    if root.join(AREAS).is_file() {
        read(root, AREAS)
    } else {
        Ok(json!({"areas": []}))
    }
}

/// The jobs of an area as the layout oracle sees them: the snapshot's cost less the setup, `needs:` read back from the emitted workflow.
fn oracle_jobs(emitted: &Value, spec: &[Value], costs: &Value, setup_s: f64, missing: &mut Vec<String>) -> Vec<Job> {
    let ids: Vec<&str> = spec.iter().filter_map(|j| j["id"].as_str()).collect();
    spec.iter()
        .map(|j| {
            let id = j["id"].as_str().unwrap_or_default();
            let key = j["cost_key"].as_str().unwrap_or(id);
            let entry = &costs["jobs"][key];
            if entry.is_null() {
                missing.push(key.to_string());
            }
            let shards = j["shards"].as_u64().or_else(|| entry["shards"].as_u64()).unwrap_or(1).max(1) as usize;
            let deps = emitted["jobs"][id]["needs"].as_array().into_iter().flatten().filter_map(Value::as_str).filter_map(|n| ids.iter().position(|x| *x == n)).collect();
            Job { id: id.to_string(), members: vec![id.to_string()], work_s: (entry["expected_s"].as_f64().unwrap_or(0.0) - setup_s).max(0.0), shards, splittable: shards > 1, deps }
        })
        .collect()
}

fn lint(root: &Path, file: &str) -> Option<String> {
    let mut cmd = Command::new("actionlint");
    cmd.arg(file).current_dir(root);
    match waits::output(&mut cmd, LINT_DEADLINE) {
        Ok(out) if out.status.success() => None,
        Ok(out) => Some(format!("{file}: actionlint: {}", String::from_utf8_lossy(&out.stdout).trim().replace('\n', " | "))),
        Err(e) => Some(format!("{file}: actionlint did not run ({e}); `mise install` provides it")),
    }
}

/// Regenerates every area; with `write` the workflow files are rewritten instead of compared.
pub fn check(root: &Path, write: bool) -> Report {
    let mut findings: Vec<String> = Vec::new();
    let (areas, costs) = match (areas(root), read(root, COSTS).or_else(|e| if root.join(COSTS).is_file() { Err(e) } else { Ok(json!({"jobs": {}})) })) {
        (Ok(a), Ok(c)) => (a, c),
        (Err(e), _) | (_, Err(e)) => return Report { json: json!({"areas": []}), findings: vec![e] },
    };
    let setup_s = areas["setup_s"].as_f64().unwrap_or(30.0);
    let cap = areas["cap"].as_u64().unwrap_or(20) as usize;
    let mut rows: Vec<Value> = Vec::new();
    for area in areas["areas"].as_array().into_iter().flatten() {
        let (name, file) = (area["name"].as_str().unwrap_or_default(), area["file"].as_str().unwrap_or_default());
        let spec: Vec<Value> = area["jobs"].as_array().cloned().unwrap_or_default();
        let emitted = match workflow(name, &spec, &area["artifacts"]) {
            Ok(w) => w,
            Err(e) => {
                findings.push(format!("{name}: {e}"));
                continue;
            }
        };
        let text = yaml(&emitted);
        if write {
            let target = root.join(file);
            if let Some(dir) = target.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            if let Err(e) = std::fs::write(&target, &text) {
                findings.push(format!("{file}: {e}"));
            }
        } else if std::fs::read_to_string(root.join(file)).ok().as_deref() != Some(text.as_str()) {
            findings.push(format!("{file} differs from its spec (`wf check --ci-graph --write` regenerates it)"));
        }
        findings.extend(lint(root, file));
        let mut missing = Vec::new();
        let seconds = makespan(&oracle_jobs(&emitted, &spec, &costs, setup_s, &mut missing), setup_s, cap);
        for key in &missing {
            findings.push(format!("{name}: no cost for `{key}` in the snapshot (`wf ci costs --refresh`)"));
        }
        let budget = area["budget_s"].as_f64().unwrap_or(f64::MAX);
        if seconds > budget {
            findings.push(format!("{name}: the simulated critical path is {seconds:.0} s, over its budget of {budget:.0} s"));
        }
        rows.push(json!({"area": name, "file": file, "jobs": spec.len() + 1, "critical_path_s": seconds.round(), "budget_s": area["budget_s"]}));
    }
    Report { json: json!({"areas": rows, "violations": findings}), findings }
}

const COSTS_SPEC: Spec = Spec { values: &[], flags: &["refresh"], positional: Positional::None, ..Spec::NONE };

/// `wf ci costs [--refresh]`: the committed cost snapshot, or a rewrite of it from the CI database for the `cost_key` of every area job (`<workflow>/<job>`).
pub fn run(verb: &str, rest: &[String]) -> Option<i32> {
    if verb != "costs" {
        return None;
    }
    let parsed = parse_spec(rest, &COSTS_SPEC)?;
    let root = wf_kit::root::repo_root();
    let fail = |why: String| {
        println!("{}", json!({"ok": false, "error": why, "next": "wf ci costs --refresh"}));
        Some(1)
    };
    if !parsed.flag("refresh") {
        return match read(&root, COSTS) {
            Ok(snapshot) => {
                println!("{snapshot}");
                Some(0)
            }
            Err(e) => fail(e),
        };
    }
    let table = match super::ci_graph_costs::from_db() {
        Ok(t) => t,
        Err(e) => return fail(format!("the job costs come from the CI database: {e}")),
    };
    let areas = match areas(&root) {
        Ok(a) => a,
        Err(e) => return fail(e),
    };
    let mut jobs = Map::new();
    let mut missing: Vec<String> = Vec::new();
    for key in areas["areas"].as_array().into_iter().flatten().flat_map(|a| a["jobs"].as_array().into_iter().flatten()).filter_map(|j| j["cost_key"].as_str()) {
        let (workflow, job) = key.split_once('/').unwrap_or(("", key));
        match table["workflows"][workflow][job].as_object() {
            Some(entry) => {
                jobs.insert(key.to_string(), json!({"expected_s": entry["expected_s"], "cold_s": entry["cold_s"], "shards": entry["shards"]}));
            }
            None => missing.push(key.to_string()),
        }
    }
    let mut sorted: Vec<(String, Value)> = jobs.into_iter().collect();
    sorted.sort_by(|a, b| a.0.cmp(&b.0));
    let snapshot = json!({"note": "Job costs of the compiled CI areas from the CI database (`wf ci costs --refresh`), cache-normalised. Refreshed on purpose, never read live: `wf check --ci-graph` is deterministic.", "jobs": Value::Object(sorted.into_iter().collect())});
    let text = serde_json::to_string_pretty(&snapshot).unwrap_or_default() + "\n";
    if let Err(e) = std::fs::write(root.join(COSTS), text) {
        return fail(format!("{COSTS}: {e}"));
    }
    println!("{}", json!({"ok": missing.is_empty(), "out": COSTS, "jobs": snapshot["jobs"].as_object().map_or(0, Map::len), "missing": missing}));
    Some(i32::from(!missing.is_empty()))
}
