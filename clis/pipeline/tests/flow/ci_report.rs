//! `wf ci db report --out`: the static document the Pages job publishes for the app's CI dashboard, read through the built binary from a sealed ledger.
use crate::support::{last_json, run_wf, RunOpts};
use serde_json::{json, Value};
use wf_bucket::ci_db::{self, JobRow, StepRow};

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
    ci_db::record_steps_at(&work.path, &[step("2", "build", 1, "Set up", 4), step("2", "build", 2, "Compile", 70), step("2", "build", 3, "Skipped step", 0)]).unwrap();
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
    assert_eq!((doc["ok"].clone(), doc["schema"].clone()), (json!(true), json!(1)));
    assert_eq!(doc["runs"][0]["run"]["run_id"], "2");
    assert_eq!(doc["runs"][0]["sha"], "sha-2");
    assert_eq!(doc["runs"][0]["ts"], 200);
    assert!(!out.with_extension("json.tmp").exists());
}

#[test]
fn given_a_run_with_skipped_and_placeholder_jobs_when_reported_then_they_are_kept_and_only_timed_steps_are_listed_longest_first() {
    let dir = tempfile::tempdir().unwrap();
    let sealed = ledger(dir.path());

    let printed = run(&["ci", "db", "report", "--sealed-file", &sealed]);

    let doc = last_json(&printed);
    let run2 = &doc["runs"][0];
    let jobs: Vec<(&str, &str)> = run2["jobs"].as_array().unwrap().iter().map(|j| (j["job"].as_str().unwrap(), j["conclusion"].as_str().unwrap())).collect();
    assert_eq!(jobs, [("build", "success"), ("deploy", "skipped"), ("report", "success")]);
    assert_eq!(run2["jobs"][2]["ts"], 0);
    let steps: Vec<&str> = run2["steps"].as_array().unwrap().iter().map(|s| s["step"].as_str().unwrap()).collect();
    assert_eq!(steps, ["Compile", "Set up"]);
}

#[test]
fn given_an_unknown_argument_when_reported_then_it_fails_and_names_the_usage() {
    let printed = run(&["ci", "db", "report", "--nope"]);

    assert_eq!(printed.exit_code, 1);
    assert_eq!(last_json(&printed)["ok"], json!(false));
}
