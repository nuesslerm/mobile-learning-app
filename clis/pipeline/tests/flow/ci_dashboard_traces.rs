//! The `traces` section of the dashboard snapshot: screen timings and data-call latencies per run, read from the committed measurement
//! database's rollup, plain or sealed in git.
use crate::support::{last_json, run_wf, RunOpts};
use serde_json::{json, Value};
use std::path::Path;
use wf_bucket::ci_db::Connection;

const KEY: &str = "0707070707070707070707070707070707070707070707070707070707070707";

fn history(path: &Path) {
    let conn = Connection::open(path).unwrap();
    conn.execute_batch(
        "CREATE TABLE runs (id TEXT PRIMARY KEY, revision TEXT, profile TEXT, suite TEXT, started TEXT DEFAULT CURRENT_TIMESTAMP, passed INTEGER);
         CREATE TABLE span_rollup (run_id TEXT, name TEXT, screen TEXT, calls INTEGER, p50_ms REAL, p95_ms REAL, max_ms REAL, PRIMARY KEY(run_id, name, screen));
         INSERT INTO runs VALUES ('r1', 'aaaaaaa1', 'local-mac', 'app-session', '2026-12-01 10:00:00', 1), ('r2', 'bbbbbbb2', 'local-mac', 'app-session', '2026-12-02 10:00:00', 1);
         INSERT INTO span_rollup VALUES
           ('r1', 'ui.fcp', 'leetcode/library', 4, 12.0, 15.0, 16.0), ('r1', 'ui.lcp', 'leetcode/library', 4, 80.0, 120.0, 130.0),
           ('r2', 'ui.fcp', 'leetcode/library', 6, 10.0, 12.0, 13.0), ('r2', 'ui.lcp', 'leetcode/library', 6, 60.0, 90.0, 95.0),
           ('r2', 'http.client GET /v1/tasks/{id}', '', 9, 30.0, 70.0, 80.0), ('r2', 'db.plan_store.getItem', '', 30, 1.0, 3.0, 4.0),
           ('r2', 'ci.job', '', 1, 1.0, 1.0, 1.0);",
    )
    .unwrap();
}

fn ledger(dir: &Path) -> String {
    let work = wf_bucket::ci_db::Working::from_sealed([7; 32], None).unwrap();
    let sealed = dir.join("ledger.sealed");
    std::fs::write(&sealed, work.sealed().unwrap()).unwrap();
    sealed.display().to_string()
}

fn dashboard(dir: &Path, database: &Path) -> Value {
    let sealed = ledger(dir);
    let opts = RunOpts::default().env("CI_DB_KEY", KEY).env("WF_PERFORMANCE_DB", &database.display().to_string());
    last_json(&run_wf(&["ci", "db", "dashboard", "--sealed-file", &sealed], &opts))
}

#[test]
fn given_a_plain_measurement_database_when_the_dashboard_is_built_then_traces_hold_screen_timings_and_calls_newest_first() {
    let dir = tempfile::tempdir().unwrap();
    let database = dir.path().join("history.sqlite");
    history(&database);

    let snapshot = dashboard(dir.path(), &database);

    let traces = snapshot["traces"].as_array().unwrap();
    let names: Vec<(&str, &str)> = traces.iter().map(|t| (t["sha"].as_str().unwrap(), t["name"].as_str().unwrap())).collect();
    assert_eq!(names, [
        ("bbbbbbb2", "db.plan_store.getItem"), ("bbbbbbb2", "http.client GET /v1/tasks/{id}"), ("bbbbbbb2", "ui.fcp"), ("bbbbbbb2", "ui.lcp"),
        ("aaaaaaa1", "ui.fcp"), ("aaaaaaa1", "ui.lcp"),
    ]);
    let lcp = traces.iter().find(|t| t["sha"] == "bbbbbbb2" && t["name"] == "ui.lcp").unwrap();
    assert_eq!((lcp["screen"].as_str(), lcp["calls"].as_i64(), lcp["p50Ms"].as_f64(), lcp["p95Ms"].as_f64()), (Some("leetcode/library"), Some(6), Some(60.0), Some(90.0)));
    assert_eq!(snapshot["tracesError"], Value::Null);
}

#[test]
fn given_a_database_sealed_in_git_when_the_dashboard_is_built_then_it_is_opened_with_the_ci_key() {
    let dir = tempfile::tempdir().unwrap();
    let plain = dir.path().join("plain.sqlite");
    history(&plain);
    let sealed = dir.path().join("history.sqlite");
    std::fs::write(&sealed, wf_bucket::seal_filter::clean(&[7; 32], &std::fs::read(&plain).unwrap()).unwrap()).unwrap();

    let snapshot = dashboard(dir.path(), &sealed);

    assert_eq!(snapshot["traces"].as_array().unwrap().len(), 6);
}

#[test]
fn given_a_database_sealed_with_another_key_when_the_dashboard_is_built_then_traces_is_empty_and_says_why_while_the_rest_still_builds() {
    let dir = tempfile::tempdir().unwrap();
    let plain = dir.path().join("plain.sqlite");
    history(&plain);
    let sealed = dir.path().join("history.sqlite");
    std::fs::write(&sealed, wf_bucket::seal_filter::clean(&[9; 32], &std::fs::read(&plain).unwrap()).unwrap()).unwrap();

    let snapshot = dashboard(dir.path(), &sealed);

    assert_eq!(snapshot["ok"], json!(true));
    assert_eq!(snapshot["traces"], json!([]));
    assert!(snapshot["tracesError"].as_str().unwrap().contains("does not open"), "{snapshot}");
}

#[test]
fn given_no_measurement_database_when_the_dashboard_is_built_then_traces_is_empty_without_an_error() {
    let dir = tempfile::tempdir().unwrap();

    let snapshot = dashboard(dir.path(), &dir.path().join("missing.sqlite"));

    assert_eq!((snapshot["traces"].clone(), snapshot["tracesError"].clone()), (json!([]), Value::Null));
}
