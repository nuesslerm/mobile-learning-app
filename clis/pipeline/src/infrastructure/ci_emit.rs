//! The emitter of the CI graph compiler: job specs in, one GitHub workflow out.
//! `plan` is the affected-set gate a job needs only when it reads its outputs; `needs:` also follow the artifacts a job consumes; each job's `if:` runs it when its dependencies
//! succeeded or were skipped; `ci-gate` is the single required check. The YAML is written by a small deterministic writer (object order is
//! the order built here), so a regenerated file differs from the committed one only when the graph did.

use serde_json::{json, Map, Value};
use std::collections::BTreeSet;
use wf_kit::args::{parse_spec, Positional, Spec};

const SPEC: Spec = Spec { values: &["spec", "name", "out"], flags: &[], positional: Positional::None, ..Spec::NONE };

const UPLOAD: &str = "actions/upload-artifact@ea165f8d65b6e75b540449e92b4886f43607fa02";
const DOWNLOAD: &str = "actions/download-artifact@d3f86a106a0bac45b974a628896c90dbdf5c8093";
const CACHE: &str = "actions/cache";
const CACHE_SHA: &str = "0057852bfaa89a56745cba8c7296529d2fc39830";

fn cache_action(op: &str) -> String {
    format!("{CACHE}/{op}@{CACHE_SHA}")
}

fn output_name(artifact: &str) -> String {
    format!("{}_cached", artifact.replace('-', "_"))
}

/// One job to emit, read from a spec file: `{id, name?, runs_on, steps, env?, needs?, or `uses` (a reusable workflow) with `with`, `secrets`, `permissions` instead of runs_on and steps, shards?, produces?, consumes?, when?, outputs?}`.
/// An artifact declared in `artifacts` with a `key` (an expression over the inputs it is built from) is built once per key: `plan` looks the key up,
/// its producer is skipped when the key exists, otherwise saves it, and every consumer restores it, so no workflow rebuilds what another already built.
/// An artifact without a key travels as a run artifact.
pub fn workflow(name: &str, jobs: &[Value], artifacts: &Value, test_plan: Option<&str>) -> Result<Value, String> {
    let keyed = |a: &str| artifacts[a]["key"].as_str().map(|key| (key.to_string(), artifacts[a]["path"].as_str().unwrap_or(".artifacts").to_string()));
    let ids: BTreeSet<&str> = jobs.iter().filter_map(|j| j["id"].as_str()).collect();
    // the root is the `setup` job of a generated workflow, else the `plan` job of a hand-made spec
    let root = if ids.contains("setup") { "setup" } else { "plan" };
    if !ids.contains(root) {
        return Err("the spec has no `plan` job, the root every other job needs".into());
    }
    let producer = |artifact: &str| jobs.iter().find(|j| j["produces"].as_array().is_some_and(|p| p.iter().any(|a| a == artifact))).and_then(|j| j["id"].as_str());
    let mut out = Map::new();
    for job in jobs {
        let id = job["id"].as_str().ok_or("a job has no id")?;
        let strs = |key: &str| -> Vec<String> { job[key].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect() };
        let mut needs: BTreeSet<String> = BTreeSet::new();
        let (produces, consumes) = (strs("produces"), strs("consumes"));
        needs.extend(strs("needs"));
        for artifact in &consumes {
            let from = producer(artifact).ok_or_else(|| format!("{id} consumes `{artifact}` which no job produces"))?;
            needs.insert(from.to_string());
        }
        let mut steps: Vec<Value> = Vec::new();
        for artifact in &consumes {
            steps.push(match keyed(artifact) {
                Some((key, path)) => json!({"name": format!("Restore {artifact}"), "uses": cache_action("restore"), "with": {"path": path, "key": key, "fail-on-cache-miss": true}}),
                None => json!({"name": format!("Download {artifact}"), "uses": DOWNLOAD, "with": {"name": artifact, "path": format!(".artifacts/{artifact}")}}),
            });
        }
        steps.extend(job["steps"].as_array().cloned().unwrap_or_default());
        let mut skip_if_cached: Vec<String> = Vec::new();
        for artifact in &produces {
            steps.push(match keyed(artifact) {
                Some((key, path)) => {
                    skip_if_cached.push(format!("needs.{root}.outputs.{} != 'true'", output_name(artifact)));
                    json!({"name": format!("Save {artifact}"), "uses": cache_action("save"), "with": {"path": path, "key": key}})
                }
                None => json!({"name": format!("Upload {artifact}"), "uses": UPLOAD, "with": {"name": artifact, "path": format!(".artifacts/{artifact}"), "if-no-files-found": "error"}}),
            });
        }
        if id == root {
            for artifact in jobs.iter().flat_map(|j| j["produces"].as_array().into_iter().flatten()).filter_map(Value::as_str) {
                if let Some((key, path)) = keyed(artifact) {
                    steps.push(json!({"name": format!("Is {artifact} built"), "id": format!("art-{artifact}"), "uses": cache_action("restore"), "with": {"path": path, "key": key, "lookup-only": true}}));
                }
            }
        }
        // `plan` is the affected-set gate: a job waits for it only when it reads its outputs, so a build runs beside it
        if id != root && (!skip_if_cached.is_empty() || job.to_string().contains(&format!("needs.{root}."))) {
            needs.insert(root.into());
        }
        let mut body = Map::new();
        body.insert("name".into(), json!(job["name"].as_str().unwrap_or(id)));
        if !needs.is_empty() {
            body.insert("needs".into(), json!(needs));
        }
        if id != root {
            let conditions: Vec<String> = job["when"].as_str().map(str::to_string).into_iter().chain(skip_if_cached).collect();
            let own = if conditions.is_empty() { String::new() } else { format!(" && ({})", conditions.join(") && (")) };
            body.insert("if".into(), json!(format!("!cancelled() && !contains(needs.*.result, 'failure'){own}")));
        }
        if id == root {
            if let Some(when) = job["when"].as_str() {
                body.insert("if".into(), json!(when));
            }
        }
        if let Some(uses) = job["uses"].as_str() {
            body.insert("uses".into(), json!(uses));
            for key in ["permissions", "with", "secrets"] {
                if !job[key].is_null() {
                    body.insert(key.into(), job[key].clone());
                }
            }
            if let Some(matrix) = job["matrix_whole"].as_str() {
                body.insert("strategy".into(), json!({"fail-fast": false, "matrix": matrix}));
            }
            out.insert(id.to_string(), Value::Object(body));
            continue;
        }
        body.insert("runs-on".into(), job["runs_on"].clone());
        if job["env"].as_object().is_some_and(|e| !e.is_empty()) {
            body.insert("env".into(), job["env"].clone());
        }
        let mut outputs = job["outputs"].as_object().cloned().unwrap_or_default();
        if id == root {
            for artifact in jobs.iter().flat_map(|j| j["produces"].as_array().into_iter().flatten()).filter_map(Value::as_str).filter(|a| keyed(a).is_some()) {
                outputs.insert(output_name(artifact), json!(format!("${{{{ steps.art-{artifact}.outputs.cache-hit }}}}")));
            }
        }
        if !outputs.is_empty() {
            body.insert("outputs".into(), Value::Object(outputs));
        }
        let shards = job["shards"].as_u64().unwrap_or(1);
        if let Some(matrix) = job["matrix"].as_str() {
            body.insert("strategy".into(), json!({"fail-fast": false, "matrix": {"bin": matrix}}));
        } else if let Some(matrix) = job["matrix_whole"].as_str() {
            body.insert("strategy".into(), json!({"fail-fast": false, "matrix": matrix}));
        } else if shards > 1 {
            body.insert("strategy".into(), json!({"fail-fast": false, "matrix": {"shard": (1..=shards).collect::<Vec<_>>()}}));
        }
        body.insert("steps".into(), json!(steps));
        out.insert(id.to_string(), Value::Object(body));
    }
    let all: Vec<&String> = out.keys().collect();
    let plan_path = "${{ runner.temp }}/plan.json";
    let plan_when = format!("!cancelled() && needs.{root}.result == 'success'");
    let mut report_steps = vec![
        json!({"uses": "actions/checkout@11d5960a326750d5838078e36cf38b85af677262", "with": {"fetch-depth": 0, "clean": false}}),
        json!({"uses": "./.github/actions/setup-job", "with": {"job": "report", "install": "false", "tailnet": "false"}}),
        json!({"uses": DOWNLOAD, "with": {"pattern": "stats-*", "merge-multiple": true, "path": "${{ runner.temp }}/runner-stats"}}),
        json!({"uses": DOWNLOAD, "with": {"pattern": "ci-db-*", "path": "${{ runner.temp }}/ci-db"}}),
        json!({"name": "Report", "if": "!cancelled()", "timeout-minutes": 6, "env": {"GITHUB_TOKEN": "${{ github.token }}", "GITHUB_REPOSITORY": "${{ github.repository }}", "GITHUB_RUN_ID": "${{ github.run_id }}", "WF_CI_RUNNER_STATS_DIR": "${{ runner.temp }}/runner-stats", "WF_CI_LEDGERS": "${{ runner.temp }}/ci-db", "E2E_SKIPPED": "${{ needs.browser.result == 'skipped' }}"}, "run": REPORT_SCRIPT}),
    ];
    let (shard_when, shard_command) = if let Some(artifact) = test_plan {
        report_steps.push(json!({"name": "The test plan", "uses": DOWNLOAD, "if": plan_when, "with": {"name": artifact, "path": "${{ runner.temp }}"}}));
        (plan_when.as_str(), "wf ci plan shard-weights --report --send --run \"$GITHUB_RUN_ID\" --plan \"$WF_CI_TEST_PLAN\"")
    } else {
        ("!cancelled() && needs.browser.result != 'skipped'", "wf ci plan shard-weights --report --send --run \"$GITHUB_RUN_ID\"")
    };
    let mut shard_env = json!({"GITHUB_RUN_ID": "${{ github.run_id }}"});
    if test_plan.is_some() {
        shard_env["WF_CI_TEST_PLAN"] = json!(plan_path);
    }
    report_steps.push(json!({"name": "Shard report", "if": shard_when, "continue-on-error": true, "timeout-minutes": 3, "env": shard_env, "run": shard_command}));
    // once at the end of the run: the jobs' CI database rows go into the sealed file on the state ref, which also stores the shard weights the next run deals from
    out.insert(
        "ci-report".into(),
        json!({
            "name": "ci-report",
            "needs": all,
            "if": "always() && (github.event_name == 'workflow_dispatch' || github.event_name == 'push')",
            "runs-on": "ubuntu-24.04",
            "env": {"WF_CI_JOB_NAME": "ci-report"},
            "permissions": {"actions": "read", "contents": "write", "id-token": "write"},
            "steps": report_steps
        }),
    );
    let all: Vec<&String> = out.keys().filter(|k| k.as_str() != "ci-report").collect();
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
    Ok(json!({"name": name, "on": {"workflow_dispatch": {}, "push": {"branches": ["dev"]}}, "permissions": {"actions": "read", "contents": "read", "id-token": "write", "checks": "write"}, "env": {"BWS_CI_DEPLOY_ACCESS_TOKEN": "${{ secrets.BWS_CI_DEPLOY_ACCESS_TOKEN }}"}, "jobs": out}))
}

/// The independent report writers run side by side, then `resources` (it lays the samples over the jobs and steps `timings` kept), then the database merge, which reads what they wrote.
const REPORT_SCRIPT: &str = r#"names=(); pids=()
start() { local name=$1; shift; "$@" >"$RUNNER_TEMP/report-$name.log" 2>&1 & names+=("$name"); pids+=($!); }
finish() {
  for i in "${!pids[@]}"; do
    # a reporting store that is down is a warning, not a red run: the tests' verdict is the gate's
    wait "${pids[$i]}" || { if [ "$1" = soft ]; then echo "::warning title=${names[$i]} failed::the CI database was not updated"; else echo "::error::${names[$i]} failed"; failed=1; fi; }
    echo "::group::${names[$i]}"; cat "$RUNNER_TEMP/report-${names[$i]}.log"; echo "::endgroup::"
  done
  names=(); pids=()
}
failed=0
start timings wf ci timings --send
start concurrency wf ci concurrency --phase end
start cache-misses wf ci cache-misses --send
finish
# resources joins each sampler file to the job and steps timings kept in CI_JOB and CI_STEP, so it runs once they are written
start resources wf ci resources --send
finish
# the merge folds in the rows the writers above kept in this job's own database, so it runs after them
mapfile -t files < <(find "$RUNNER_TEMP/ci-db" "$RUNNER_TEMP/wf-ci-db" -name rows.sqlite 2>/dev/null)
# only the e2e lanes keep rows, so a run that skipped them has nothing else to merge
[ "${#files[@]}" -gt 0 ] || [ "$E2E_SKIPPED" = true ] || { echo "no job kept CI database rows"; exit 1; }
if [ "${#files[@]}" -gt 0 ]; then
  start database wf ci db merge "${files[@]}"
  finish soft
fi
exit $failed
"#;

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

/// A literal block keeps a string only when no line starts with a space or a tab (the block's indentation would be guessed from it), ends in
/// whitespace, or holds a control character; any other string is written as a double-quoted scalar.
fn block_safe(s: &str) -> bool {
    !s.starts_with([' ', '\t', '\n']) && !s.contains('\r') && s.split('\n').all(|l| !l.ends_with([' ', '\t'])) && !s.chars().any(|c| c.is_control() && c != '\n')
}

fn write_entry(head: &str, val: &Value, indent: usize, out: &mut String) {
    match val {
        Value::String(s) if s.contains('\n') && block_safe(s) => {
            let chomp = match s.len() - s.trim_end_matches('\n').len() {
                0 => "-",
                1 => "",
                _ => "+",
            };
            out.push_str(&format!("{head}: |{chomp}\n"));
            let body = if chomp == "+" { s.strip_suffix('\n').unwrap_or(s) } else { s.trim_end_matches('\n') };
            for line in body.split('\n') {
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
        println!("{}", json!({"ok": false, "error": why, "next": "wf ci generate --spec jobs.json --out .github/workflows/<name>.yml"}));
        Some(1)
    };
    let Some(path) = parsed.val("spec") else { return fail("--spec <file> is required".into()) };
    let spec: Value = match std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}")).and_then(|t| serde_json::from_str(&t).map_err(|e| format!("{path}: {e}"))) {
        Ok(spec) => spec,
        Err(why) => return fail(why),
    };
    let (jobs, artifacts) = match spec.as_array() {
        Some(list) => (list.clone(), json!({})),
        None => (spec["jobs"].as_array().cloned().unwrap_or_default(), spec["artifacts"].clone()),
    };
    let text = match workflow(parsed.val("name").unwrap_or("ci"), &jobs, &artifacts, None) {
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
    fn needs_follow_the_artifacts_and_a_job_waits_for_plan_only_when_it_reads_it_and_the_gate_for_all() {
        // Given a plan, a build that produces `wf` and a sharded test job that consumes it
        // When the workflow is emitted
        let w = workflow("ci", &spec(), &json!({}), None).unwrap();

        // Then the tests need plan (their gate reads it) and build, build needs nothing (it reads no plan output), and ci-gate needs all three
        assert_eq!(w["jobs"]["tests"]["needs"], json!(["build", "plan"]));
        assert!(w["jobs"]["build"].get("needs").is_none());
        assert_eq!(w["jobs"]["ci-gate"]["needs"], json!(["plan", "build", "tests"]));
        assert_eq!(w["jobs"]["tests"]["strategy"]["matrix"]["shard"], json!([1, 2]));
    }

    #[test]
    fn a_keyed_artifact_is_built_once_per_key_and_restored_by_its_consumers() {
        // Given the wf artifact keyed on the inputs it is built from
        let artifacts = json!({"wf": {"path": "bin", "key": "wfbin-${{ hashFiles('clis/**') }}"}});

        // When the workflow is emitted
        let w = workflow("ci", &spec(), &artifacts, None).unwrap();

        // Then plan looks the key up and exposes it, the build is skipped on a hit and saves otherwise, and the tests restore or fail
        assert_eq!(w["jobs"]["plan"]["outputs"]["wf_cached"], json!("${{ steps.art-wf.outputs.cache-hit }}"));
        assert_eq!(w["jobs"]["plan"]["steps"][1]["with"]["lookup-only"], json!(true));
        assert!(w["jobs"]["build"]["if"].as_str().unwrap().ends_with("&& (needs.plan.outputs.wf_cached != 'true')"));
        assert!(w["jobs"]["build"]["steps"][1]["uses"].as_str().unwrap().starts_with("actions/cache/save@"));
        assert_eq!(w["jobs"]["tests"]["steps"][0]["with"]["fail-on-cache-miss"], json!(true));
    }

    #[test]
    fn a_job_runs_when_its_dependencies_were_skipped_but_not_when_one_failed() {
        // Given the tests job gated by a plan output
        // When the workflow is emitted
        let w = workflow("ci", &spec(), &json!({}), None).unwrap();

        // Then its guard keeps the skip-safe form and carries the gate condition
        assert_eq!(w["jobs"]["tests"]["if"], json!("!cancelled() && !contains(needs.*.result, 'failure') && (needs.plan.outputs.core == 'true')"));
    }

    #[test]
    fn a_consumed_artifact_nobody_produces_is_an_error() {
        // Given a job that consumes an artifact no job produces
        let bad = vec![json!({"id": "plan", "runs_on": "ubuntu-latest", "steps": []}), json!({"id": "x", "runs_on": "ubuntu-latest", "steps": [], "consumes": ["ghost"]})];

        // When it is emitted, then it names the artifact
        assert!(workflow("ci", &bad, &json!({}), None).unwrap_err().contains("ghost"));
    }

    #[test]
    fn given_a_job_with_its_own_environment_when_emitted_then_the_job_carries_it_and_the_report_job_names_itself() {
        // Given a sharded job that names itself to the steps it runs
        let mut jobs = spec();
        jobs[2]["env"] = json!({"WF_CI_JOB_NAME": "tests ${{ matrix.shard }}"});
        // When the workflow is emitted
        let w = workflow("ci", &jobs, &json!({}), None).unwrap();
        // Then the job's env holds it, a job without one has none, and the report job's sampler names the report job
        assert_eq!(w["jobs"]["tests"]["env"], json!({"WF_CI_JOB_NAME": "tests ${{ matrix.shard }}"}));
        assert!(w["jobs"]["build"].get("env").is_none());
        assert_eq!(w["jobs"]["ci-report"]["env"]["WF_CI_JOB_NAME"], json!("ci-report"));
    }

    #[test]
    fn given_the_report_script_when_it_runs_then_resources_starts_only_after_timings_has_finished() {
        // Given the report job's script with a `wf` that notes when each writer starts and ends, and no job database to merge
        let dir = tempfile::tempdir().unwrap();
        let (bin, journal) = (dir.path().join("bin"), dir.path().join("journal"));
        std::fs::create_dir_all(&bin).unwrap();
        let fake = format!("#!/usr/bin/env bash\necho \"$2 start\" >> '{0}'\necho \"$2 end\" >> '{0}'\n", journal.display());
        std::fs::write(bin.join("wf"), fake).unwrap();
        std::fs::set_permissions(bin.join("wf"), std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap_or_default());
        // When it runs
        let mut child = std::process::Command::new("bash")
            .args(["-c", REPORT_SCRIPT])
            .env("PATH", path)
            .env("RUNNER_TEMP", dir.path())
            .env("E2E_SKIPPED", "true")
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let status = waits::wait_until("the report script", std::time::Duration::from_secs(60), || child.try_wait().transpose()).unwrap_or_else(|missed| {
            let _ = child.kill();
            panic!("{missed}")
        });
        // Then every writer ran, and timings had ended before resources began
        assert!(status.is_ok_and(|s| s.success()));
        let lines: Vec<String> = std::fs::read_to_string(&journal).unwrap().lines().map(str::to_string).collect();
        let at = |line: &str| lines.iter().position(|l| l == line).unwrap_or_else(|| panic!("no `{line}` in {lines:?}"));
        assert!(at("timings end") < at("resources start"), "{lines:?}");
        assert!(["concurrency end", "cache-misses end"].iter().all(|l| at(l) < at("resources start")), "{lines:?}");
    }

    #[test]
    fn the_yaml_is_stable_and_reads_back_as_the_same_structure() {
        // Given an emitted workflow
        let w = workflow("ci", &spec(), &json!({}), None).unwrap();

        // When it is written twice and parsed back
        let (a, b) = (yaml(&w), yaml(&w));
        let parsed = yaml_rust2::YamlLoader::load_from_str(&a).unwrap();

        // Then the text is identical and the parse holds the same jobs
        assert_eq!(a, b);
        assert_eq!(parsed[0]["jobs"]["tests"]["runs-on"].as_str(), Some("ubuntu-latest"));
        assert_eq!(parsed[0]["jobs"]["tests"]["steps"][0]["uses"].as_str(), Some(DOWNLOAD));
        assert_eq!(parsed[0]["jobs"]["plan"]["outputs"]["core"].as_str(), Some("${{ steps.plan.outputs.core }}"));
    }
}
