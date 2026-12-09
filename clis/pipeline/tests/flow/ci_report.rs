//! `wf ci db report --out`: the static document the Pages job publishes for the app's CI dashboard, read through the built binary from a sealed ledger.
use crate::support::{last_json, run_wf, RunOpts};
use serde_json::{json, Value};
use wf_bucket::ci_db::{self, CommandRow, JobRow, StepResources, StepRow};

const KEY: &str = "0707070707070707070707070707070707070707070707070707070707070707";

fn job(run: &str, name: &str, ts: i64, secs: i64, conclusion: &str) -> JobRow {
    JobRow { run: run.into(), sha: format!("sha-{run}"), ts, kind: "core".into(), job: name.into(), secs, queued: 0, conclusion: Some(conclusion.into()), started: None, group_key: None, step: None, excerpt: None, queued_s: None, runner: None }
}

fn step(run: &str, job: &str, no: i64, name: &str, secs: i64) -> StepRow {
    StepRow { run: run.into(), job: job.into(), step_no: no, step: name.into(), started: None, completed: None, duration_s: Some(secs), conclusion: Some("success".into()) }
}

fn ledger(dir: &std::path::Path) -> String {
    let work = ci_db::Working::from_sealed([7; 32], None).unwrap();
    let conn = work.connect().unwrap();
    ci_db::ensure_ledger(&conn).unwrap();
    for run in ["1", "2"] {
        ci_db::record_run_profile_at(&work.path, &ci_db::RunProfile { run: run.into(), workflow: "core".into(), wall_s: 90.0, runner_s: 150.0, peak_jobs: 2, avg_jobs: 1.5, queue_s_total: 1.0, queue_s_max: 1.0, jobs: 2, critical_path_job: "build".into(), critical_path_s: 90.0, parallel_efficiency: 0.6 }).unwrap();
    }
    ci_db::record_jobs_at(&work.path, &[job("1", "build", 100, 60, "success"), job("2", "build", 200, 90, "success"), job("2", "deploy", 200, 0, "skipped"), job("2", "report", 0, 5, "success")]).unwrap();
    ci_db::record_steps_at(&work.path, &[step("1", "build", 2, "Compile", 50), step("2", "build", 1, "Set up", 4), step("2", "build", 2, "Compile", 70), StepRow { conclusion: Some("skipped".into()), ..step("2", "build", 3, "Skipped step", 0) }]).unwrap();
    ci_db::record_step_resources_at(&work.path, &[StepResources { run: "2".into(), job: "build".into(), step_no: 2, step: "Compile".into(), duration_s: 70.0, idle_s: 3.0, saturated_s: 40.0, iowait_avg: 0.5 }]).unwrap();
    let command = |seq: i64, text: &str| CommandRow { run: "2".into(), job: "build".into(), step_no: 2, seq, parent_step: "Compile".into(), command: text.into(), category: "build".into(), subcategory: "cargo".into(), source: "gh-log-group".into(), started_ms: None, ended_ms: None, duration_ms: 1000, outcome: Some("success".into()) };
    ci_db::record_commands_at(&work.path, &[command(0, "cargo build"), command(1, "cargo test")]).unwrap();
    drop(conn);
    let sealed = dir.join("ledger.sealed");
    std::fs::write(&sealed, work.sealed().unwrap()).unwrap();
    sealed.display().to_string()
}

fn run(args: &[&str]) -> crate::support::RunResult {
    run_wf(args, &RunOpts::default().env("CI_DB_KEY", KEY))
}

#[test]
fn given_a_ledger_when_the_report_is_written_with_out_then_the_file_holds_the_document_with_ok_and_the_newest_run_first() {
    let dir = tempfile::tempdir().unwrap();
    let sealed = ledger(dir.path());
    let out = dir.path().join("site/ci/report.json");

    let printed = run(&["ci", "db", "report", "--sealed-file", &sealed, "--out", &out.display().to_string()]);

    assert_eq!(printed.exit_code, 0, "{}{}", printed.stdout, printed.stderr);
    assert_eq!(last_json(&printed)["runs"], json!(2));
    let doc: Value = serde_json::from_slice(&std::fs::read(&out).unwrap()).unwrap();
    assert_eq!((doc["ok"].clone(), doc["schema"].clone()), (json!(true), json!(2)));
    assert_eq!(doc["runs"][0]["run"]["run_id"], "2");
    assert_eq!(doc["runs"][0]["sha"], "sha-2");
    assert_eq!(doc["runs"][0]["ts"], 200);
    assert!(!out.with_extension("json.tmp").exists());
}

#[test]
fn given_a_run_with_skipped_and_placeholder_jobs_when_reported_then_they_are_kept_and_every_step_is_listed_under_its_job_with_times_resources_and_commands() {
    let dir = tempfile::tempdir().unwrap();
    let sealed = ledger(dir.path());

    let printed = run(&["ci", "db", "report", "--sealed-file", &sealed]);

    let doc = last_json(&printed);
    let run2 = &doc["runs"][0];
    let jobs: Vec<(&str, &str)> = run2["jobs"].as_array().unwrap().iter().map(|j| (j["job"].as_str().unwrap(), j["conclusion"].as_str().unwrap())).collect();
    assert_eq!(jobs, [("build", "success"), ("deploy", "skipped"), ("report", "success")]);
    assert_eq!(run2["jobs"][2]["ts"], 0);
    let steps = &run2["jobs"][0]["steps"];
    let names: Vec<&str> = steps.as_array().unwrap().iter().map(|s| s["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["Set up", "Compile", "Skipped step"]);
    assert_eq!((steps[1]["durationS"].clone(), steps[1]["idleS"].clone(), steps[1]["saturatedS"].clone()), (json!(70.0), json!(3.0), json!(40.0)));
    assert_eq!((steps[0]["idleS"].clone(), steps[0]["saturatedS"].clone()), (Value::Null, Value::Null));
    let commands: Vec<&str> = steps[1]["commands"].as_array().unwrap().iter().map(|c| c["command"].as_str().unwrap()).collect();
    assert_eq!(commands, ["cargo build", "cargo test"]);
    assert_eq!(run2["commandsKept"], true);
}

#[test]
fn given_a_step_in_both_runs_when_reported_then_the_aggregate_compares_the_newer_run_with_the_older_and_leaves_out_the_skipped_step() {
    let dir = tempfile::tempdir().unwrap();
    let sealed = ledger(dir.path());

    let printed = run(&["ci", "db", "report", "--sealed-file", &sealed]);

    let doc = last_json(&printed);
    assert_eq!(doc["period"], json!({ "currentRuns": 1, "previousRuns": 1, "currentFrom": 200 }));
    let keys: Vec<&str> = doc["stepAggregates"].as_array().unwrap().iter().map(|a| a["key"].as_str().unwrap()).collect();
    assert_eq!(keys, ["build / Compile", "build / Set up"]);
    let compile = &doc["stepAggregates"][0];
    assert_eq!((compile["n"].clone(), compile["currentP50"].clone(), compile["previousP50"].clone(), compile["changePct"].clone()), (json!(2), json!(70.0), json!(50.0), json!(40.0)));
    let trend: Vec<&str> = compile["trend"].as_array().unwrap().iter().map(|p| p["runId"].as_str().unwrap()).collect();
    assert_eq!(trend, ["1", "2"]);
}

#[test]
fn given_an_unknown_argument_when_reported_then_it_fails_and_names_the_usage() {
    let printed = run(&["ci", "db", "report", "--nope"]);

    assert_eq!(printed.exit_code, 1);
    assert_eq!(last_json(&printed)["ok"], json!(false));
}

fn long_step_ledger(dir: &std::path::Path) -> String {
    let work = ci_db::Working::from_sealed([7; 32], None).unwrap();
    let conn = work.connect().unwrap();
    ci_db::ensure_ledger(&conn).unwrap();
    for run in ["1", "2"] {
        ci_db::record_run_profile_at(&work.path, &ci_db::RunProfile { run: run.into(), workflow: "core".into(), wall_s: 300.0, runner_s: 300.0, peak_jobs: 1, avg_jobs: 1.0, queue_s_total: 0.0, queue_s_max: 0.0, jobs: 1, critical_path_job: "build".into(), critical_path_s: 300.0, parallel_efficiency: 1.0 }).unwrap();
    }
    ci_db::record_jobs_at(&work.path, &[job("1", "build", 100, 300, "success"), job("2", "build", 200, 300, "success")]).unwrap();
    ci_db::record_steps_at(&work.path, &[step("1", "build", 1, "Compile", 150), step("2", "build", 1, "Compile", 170), step("2", "build", 2, "Lint", 20)]).unwrap();
    drop(conn);
    let sealed = dir.join("ledger.sealed");
    std::fs::write(&sealed, work.sealed().unwrap()).unwrap();
    sealed.display().to_string()
}

#[test]
fn given_a_long_step_without_a_breakdown_that_the_baseline_does_not_list_when_reported_then_it_fails_naming_the_step_and_still_writes_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let sealed = long_step_ledger(dir.path());
    let (out, baseline) = (dir.path().join("report.json"), dir.path().join("baseline.json"));
    std::fs::write(&baseline, "[]").unwrap();

    let printed = run(&["ci", "db", "report", "--sealed-file", &sealed, "--out", &out.display().to_string(), "--baseline", &baseline.display().to_string()]);

    assert_eq!(printed.exit_code, 1, "{}{}", printed.stdout, printed.stderr);
    assert_eq!(last_json(&printed)["newUncovered"], json!(["build / Compile"]));
    let doc: Value = serde_json::from_slice(&std::fs::read(&out).unwrap()).unwrap();
    assert_eq!((doc["uncovered"].clone(), doc["longStepS"].clone()), (json!(["build / Compile"]), json!(120.0)));
}

#[test]
fn given_a_baseline_that_lists_the_uncovered_step_and_one_now_covered_when_reported_then_it_passes_and_names_the_stale_entry() {
    let dir = tempfile::tempdir().unwrap();
    let sealed = long_step_ledger(dir.path());
    let (out, baseline) = (dir.path().join("report.json"), dir.path().join("baseline.json"));
    std::fs::write(&baseline, r#"["build / Compile", "ios / Run learner journeys"]"#).unwrap();

    let printed = run(&["ci", "db", "report", "--sealed-file", &sealed, "--out", &out.display().to_string(), "--baseline", &baseline.display().to_string()]);

    assert_eq!(printed.exit_code, 0, "{}{}", printed.stdout, printed.stderr);
    let summary = last_json(&printed);
    assert_eq!((summary["uncovered"].clone(), summary["newUncovered"].clone(), summary["staleBaseline"].clone()), (json!(["build / Compile"]), json!([]), json!(["ios / Run learner journeys"])));
}

#[test]
fn given_a_failed_flow_test_and_its_binarys_counts_when_reported_then_the_tests_section_counts_the_run_and_carries_the_failure() {
    let dir = tempfile::tempdir().unwrap();
    let work = ci_db::Working::from_sealed([7; 32], None).unwrap();
    let conn = work.connect().unwrap();
    ci_db::ensure_ledger(&conn).unwrap();
    ci_db::record_run_profile_at(&work.path, &ci_db::RunProfile { run: "3".into(), workflow: "core".into(), wall_s: 120.0, runner_s: 120.0, peak_jobs: 1, avg_jobs: 1.0, queue_s_total: 0.0, queue_s_max: 0.0, jobs: 1, critical_path_job: "core-tests (3/6)".into(), critical_path_s: 120.0, parallel_efficiency: 1.0 }).unwrap();
    ci_db::record_jobs_at(&work.path, &[job("3", "core-tests (3/6)", 300, 120, "failure")]).unwrap();
    ci_db::record_steps_at(&work.path, &[step("3", "core-tests (3/6)", 7, "Flow, typecheck, lint and unit tests", 100)]).unwrap();
    let failed = ci_db::TestRow {
        run: "3".into(), job: "core-tests (3/6)".into(), stage: "flow-tests".into(), unit: "mla-tamagui".into(), suite: "CI home".into(), test: "given a run, then a chip".into(), ms: 812, outcome: "failed".into(),
        basis: "reported".into(), failure: Some("expected 1 to be 2".into()), location: Some("ui/a.flow.test.tsx:42".into()), stack: None,
    };
    ci_db::record_tests_at(&work.path, &[failed]).unwrap();
    let total = ci_db::CiTestTotal { run_id: "3".into(), job: "core-tests (3/6)".into(), stage: "flow-tests".into(), unit: "mla-tamagui".into(), suite: "vitest".into(), passed: 412, failed: 1, skipped: 0, ms: Some(80_000) };
    ci_db::record_test_totals_at(&work.path, &[total]).unwrap();
    drop(conn);
    let sealed = dir.path().join("ledger.sealed");
    std::fs::write(&sealed, work.sealed().unwrap()).unwrap();
    let out = dir.path().join("report.json");

    let printed = run(&["ci", "db", "report", "--sealed-file", &sealed.display().to_string(), "--out", &out.display().to_string()]);

    assert_eq!(printed.exit_code, 0, "{}{}", printed.stdout, printed.stderr);
    assert_eq!(last_json(&printed)["tests"]["flow"], json!({ "runs": 1, "tests": 1, "failing": 1, "flaky": 0 }));
    let doc: Value = serde_json::from_slice(&std::fs::read(&out).unwrap()).unwrap();
    let flow = &doc["tests"]["kinds"][0];
    assert_eq!((flow["kind"].clone(), flow["runs"][0]["passed"].clone(), flow["runs"][0]["failed"].clone(), flow["runs"][0]["counted"].clone()), (json!("flow"), json!(412), json!(1), json!("totals")));
    assert_eq!(flow["tests"][0]["failure"]["message"], "expected 1 to be 2");
    assert_eq!(flow["newlyFailing"], json!(["mla-tamagui / CI home / given a run, then a chip"]));
}
