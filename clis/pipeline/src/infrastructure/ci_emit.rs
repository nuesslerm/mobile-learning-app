//! The emitter of the CI graph compiler: job specs in, one GitHub workflow out.
//! `plan` is the root every other job needs; `needs:` also follow the artifacts a job consumes; each job's `if:` runs it when its dependencies
//! succeeded or were skipped; `ci-gate` is the single required check. The YAML is written by a small deterministic writer (object order is
//! the order built here), so a regenerated file differs from the committed one only when the graph did.

use serde_json::{json, Map, Value};
use std::collections::BTreeSet;
use wf_kit::args::{parse_spec, Positional, Spec};

const SPEC: Spec = Spec { values: &["spec", "name", "out"], flags: &[], positional: Positional::None, ..Spec::NONE };

/// One job to emit, read from a spec file: `{id, runs_on, steps, shards?, produces?, consumes?, when?, outputs?}`.
pub fn workflow(name: &str, jobs: &[Value]) -> Result<Value, String> {
    let ids: BTreeSet<&str> = jobs.iter().filter_map(|j| j["id"].as_str()).collect();
    if !ids.contains("plan") {
        return Err("the spec has no `plan` job, the root every other job needs".into());
    }
    let producer = |artifact: &str| jobs.iter().find(|j| j["produces"].as_array().is_some_and(|p| p.iter().any(|a| a == artifact))).and_then(|j| j["id"].as_str());
    let mut out = Map::new();
    for job in jobs {
        let id = job["id"].as_str().ok_or("a job has no id")?;
        let strs = |key: &str| -> Vec<String> { job[key].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect() };
        let mut needs: BTreeSet<String> = BTreeSet::new();
        if id != "plan" {
            needs.insert("plan".into());
        }
        let (produces, consumes) = (strs("produces"), strs("consumes"));
        for artifact in &consumes {
            let from = producer(artifact).ok_or_else(|| format!("{id} consumes `{artifact}` which no job produces"))?;
            needs.insert(from.to_string());
        }
        let mut steps: Vec<Value> = Vec::new();
        for artifact in &consumes {
            steps.push(json!({"name": format!("Download {artifact}"), "uses": "actions/download-artifact@v4", "with": {"name": artifact, "path": format!(".artifacts/{artifact}")}}));
        }
        steps.extend(job["steps"].as_array().cloned().unwrap_or_default());
        for artifact in &produces {
            steps.push(json!({"name": format!("Upload {artifact}"), "uses": "actions/upload-artifact@v4", "with": {"name": artifact, "path": format!(".artifacts/{artifact}"), "if-no-files-found": "error"}}));
        }
        let mut body = Map::new();
        body.insert("name".into(), json!(id));
        if !needs.is_empty() {
            body.insert("needs".into(), json!(needs));
        }
        if id != "plan" {
            let own = job["when"].as_str().map(|w| format!(" && ({w})")).unwrap_or_default();
            body.insert("if".into(), json!(format!("!cancelled() && !contains(needs.*.result, 'failure'){own}")));
        }
        body.insert("runs-on".into(), job["runs_on"].clone());
        if job["outputs"].is_object() {
            body.insert("outputs".into(), job["outputs"].clone());
        }
        let shards = job["shards"].as_u64().unwrap_or(1);
        if shards > 1 {
            body.insert("strategy".into(), json!({"fail-fast": false, "matrix": {"shard": (1..=shards).collect::<Vec<_>>()}}));
        }
        body.insert("steps".into(), json!(steps));
        out.insert(id.to_string(), Value::Object(body));
    }
    let all: Vec<&String> = out.keys().collect();
    out.insert(
        "ci-gate".into(),
        json!({
            "name": "ci-gate",
            "needs": all,
            "if": "always()",
            "runs-on": "ubuntu-latest",
            "steps": [{"name": "Fail when any job failed or was cancelled", "run": "test \"${{ contains(needs.*.result, 'failure') || contains(needs.*.result, 'cancelled') }}\" = false"}]
        }),
    );
    Ok(json!({"name": name, "on": {"workflow_dispatch": {}, "push": {"branches": ["dev"]}}, "jobs": out}))
}

fn plain(s: &str) -> bool {
    !s.is_empty()
        && s.chars().all(|c| c.is_ascii_alphanumeric() || "_./-".contains(c))
        && !matches!(s, "true" | "false" | "null" | "yes" | "no" | "on" | "off")
        && s.parse::<f64>().is_err()
        && !s.starts_with('-')
}

fn scalar(v: &Value) -> String {
    match v {
        Value::String(s) if plain(s) => s.clone(),
        Value::String(s) => serde_json::to_string(s).unwrap_or_default(),
        other => other.to_string(),
    }
}

fn is_scalar(v: &Value) -> bool {
    !matches!(v, Value::Object(m) if !m.is_empty()) && !matches!(v, Value::Array(a) if !a.is_empty())
}

fn write_value(v: &Value, indent: usize, out: &mut String) {
    let pad = " ".repeat(indent);
    match v {
        Value::Object(map) => {
            for (k, val) in map {
                write_entry(&format!("{pad}{}", scalar(&json!(k))), val, indent, out);
            }
        }
        Value::Array(items) => {
            for item in items {
                match item {
                    Value::Object(map) if !map.is_empty() => {
                        let mut inner = String::new();
                        write_value(item, indent + 2, &mut inner);
                        out.push_str(&format!("{pad}- {}", inner.trim_start()));
                    }
                    other => out.push_str(&format!("{pad}- {}\n", scalar(other))),
                }
            }
        }
        other => out.push_str(&format!("{pad}{}\n", scalar(other))),
    }
}

fn write_entry(head: &str, val: &Value, indent: usize, out: &mut String) {
    match val {
        Value::String(s) if s.contains('\n') => {
            out.push_str(&format!("{head}: |\n"));
            for line in s.trim_end_matches('\n').split('\n') {
                out.push_str(&if line.is_empty() { "\n".to_string() } else { format!("{}{line}\n", " ".repeat(indent + 2)) });
            }
        }
        Value::Object(m) if m.is_empty() => out.push_str(&format!("{head}: {{}}\n")),
        Value::Array(a) if a.is_empty() => out.push_str(&format!("{head}: []\n")),
        v if is_scalar(v) => out.push_str(&format!("{head}: {}\n", scalar(v))),
        v => {
            out.push_str(&format!("{head}:\n"));
            write_value(v, indent + 2, out);
        }
    }
}

/// The workflow as block-style YAML, scalars plain when safe and JSON-quoted otherwise.
pub fn yaml(v: &Value) -> String {
    let mut out = String::new();
    write_value(v, 0, &mut out);
    out
}

/// `wf ci generate --spec <file> [--name <workflow>] [--out <path>]`: the workflow YAML of a job spec file, printed or written.
pub fn run(verb: &str, rest: &[String]) -> Option<i32> {
    if verb != "generate" {
        return None;
    }
    let parsed = parse_spec(rest, &SPEC)?;
    let fail = |why: String| {
        println!("{}", json!({"ok": false, "error": why, "next": "wf ci generate --spec jobs.json --out .github/workflows/ci.yml"}));
        Some(1)
    };
    let Some(path) = parsed.val("spec") else { return fail("--spec <file> is required".into()) };
    let jobs: Vec<Value> = match std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}")).and_then(|t| serde_json::from_str(&t).map_err(|e| format!("{path}: {e}"))) {
        Ok(jobs) => jobs,
        Err(why) => return fail(why),
    };
    let text = match workflow(parsed.val("name").unwrap_or("ci"), &jobs) {
        Ok(w) => yaml(&w),
        Err(why) => return fail(why),
    };
    match parsed.val("out") {
        Some(out) => match std::fs::write(out, &text) {
            Ok(()) => println!("{}", json!({"ok": true, "out": out, "jobs": jobs.len() + 1})),
            Err(e) => return fail(format!("{out}: {e}")),
        },
        None => print!("{text}"),
    }
    Some(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec() -> Vec<Value> {
        vec![
            json!({"id": "plan", "runs_on": "ubuntu-latest", "steps": [{"run": "wf ci plan"}], "outputs": {"core": "${{ steps.plan.outputs.core }}"}}),
            json!({"id": "build", "runs_on": "ubuntu-latest", "steps": [{"run": "cargo build"}], "produces": ["wf"]}),
            json!({"id": "tests", "runs_on": "ubuntu-latest", "steps": [{"run": "wf test run"}], "consumes": ["wf"], "shards": 2, "when": "needs.plan.outputs.core == 'true'"}),
        ]
    }

    #[test]
    fn needs_follow_the_artifacts_and_every_job_waits_for_plan_and_the_gate_for_all() {
        // Given a plan, a build that produces `wf` and a sharded test job that consumes it
        // When the workflow is emitted
        let w = workflow("ci", &spec()).unwrap();

        // Then the tests need plan and build, build needs plan, and ci-gate needs all three
        assert_eq!(w["jobs"]["tests"]["needs"], json!(["build", "plan"]));
        assert_eq!(w["jobs"]["build"]["needs"], json!(["plan"]));
        assert_eq!(w["jobs"]["ci-gate"]["needs"], json!(["plan", "build", "tests"]));
        assert_eq!(w["jobs"]["tests"]["strategy"]["matrix"]["shard"], json!([1, 2]));
    }

    #[test]
    fn a_job_runs_when_its_dependencies_were_skipped_but_not_when_one_failed() {
        // Given the tests job gated by a plan output
        // When the workflow is emitted
        let w = workflow("ci", &spec()).unwrap();

        // Then its guard keeps the skip-safe form and carries the gate condition
        assert_eq!(w["jobs"]["tests"]["if"], json!("!cancelled() && !contains(needs.*.result, 'failure') && (needs.plan.outputs.core == 'true')"));
    }

    #[test]
    fn a_consumed_artifact_nobody_produces_is_an_error() {
        // Given a job that consumes an artifact no job produces
        let bad = vec![json!({"id": "plan", "runs_on": "ubuntu-latest", "steps": []}), json!({"id": "x", "runs_on": "ubuntu-latest", "steps": [], "consumes": ["ghost"]})];

        // When it is emitted, then it names the artifact
        assert!(workflow("ci", &bad).unwrap_err().contains("ghost"));
    }

    #[test]
    fn the_yaml_is_stable_and_reads_back_as_the_same_structure() {
        // Given an emitted workflow
        let w = workflow("ci", &spec()).unwrap();

        // When it is written twice and parsed back
        let (a, b) = (yaml(&w), yaml(&w));
        let parsed = yaml_rust2::YamlLoader::load_from_str(&a).unwrap();

        // Then the text is identical and the parse holds the same jobs
        assert_eq!(a, b);
        assert_eq!(parsed[0]["jobs"]["tests"]["runs-on"].as_str(), Some("ubuntu-latest"));
        assert_eq!(parsed[0]["jobs"]["tests"]["steps"][0]["uses"].as_str(), Some("actions/download-artifact@v4"));
        assert_eq!(parsed[0]["jobs"]["plan"]["outputs"]["core"].as_str(), Some("${{ steps.plan.outputs.core }}"));
    }
}
