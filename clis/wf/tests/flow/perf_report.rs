//! `wf perf report`: seeded through `wf perf history --import`, read through the binary.
use crate::support::{run_wf, RunOpts, RunResult};
use serde_json::{json, Value};
use std::path::Path;

fn frame_report(commit: &str, at: &str, p95: f64) -> Value {
    json!({
        "ok": true, "commit": commit, "recordedAt": at,
        "env": { "platform": "android", "device": "sim", "journey": "tamil-review", "journeyVersion": 1 },
        "metrics": {
            "android.frameP95Ms": { "unit": "ms", "median": p95, "min": p95, "max": p95, "values": [p95] },
            "android.jankyPct": { "unit": "%", "median": 2.0, "min": 2.0, "max": 2.0, "values": [2.0] },
        },
    })
}

fn opts(db: &Path) -> RunOpts {
    RunOpts::default().env("WF_PERFORMANCE_DB", db.to_str().unwrap()).env("GITHUB_ACTIONS", "")
}

fn seed(dir: &Path, db: &Path, runs: &[(&str, &str, f64, &str)]) {
    for (commit, at, p95, ci) in runs {
        let file = dir.join(format!("{commit}.json"));
        std::fs::write(&file, frame_report(commit, at, *p95).to_string()).unwrap();
        let out = run_wf(&["perf", "history", "--import", file.to_str().unwrap(), "--ci-run", ci, "--profile", "sdk-emulator-480x1040-60hz"], &opts(db));
        assert_eq!(out.exit_code, 0, "{}{}", out.stdout, out.stderr);
    }
}

fn json_of(run: &RunResult) -> Value {
    serde_json::from_str(run.stdout.trim()).unwrap_or_else(|e| panic!("{e}: {}", run.stdout))
}

fn keys(value: &Value) -> Vec<&str> {
    let mut keys: Vec<&str> = value.as_object().unwrap().keys().map(String::as_str).collect();
    keys.sort_unstable();
    keys
}

#[test]
fn given_two_runs_where_the_second_is_slower_when_reported_then_the_frame_metric_regressed_and_the_run_exits_zero() {
    let tmp = tempfile::tempdir().unwrap();
    let db = tmp.path().join("history.sqlite");
    seed(tmp.path(), &db, &[("aaa", "2026-12-01T10:00:00Z", 10.0, "11"), ("bbb", "2026-12-02T10:00:00Z", 20.0, "12")]);

    let run = run_wf(&["perf", "report", "--json"], &opts(&db));

    assert_eq!(run.exit_code, 0, "{}{}", run.stdout, run.stderr);
    let doc = json_of(&run);
    assert_eq!((doc["summary"]["regressed"].as_i64(), doc["summary"]["same"].as_i64()), (Some(1), Some(1)), "{doc}");
    let report = &doc["reports"][0];
    assert_eq!((report["run"]["app_sha"].as_str(), report["baseline"]["app_sha"].as_str()), (Some("bbb"), Some("aaa")));
    let p95 = report["regressions"].as_array().unwrap().iter().find(|r| r["metric"] == "frame_p95_ms").unwrap();
    assert_eq!((p95["verdict"].as_str(), p95["baseline"].as_f64(), p95["value"].as_f64(), p95["delta_pct"].as_f64()), (Some("regressed"), Some(10.0), Some(20.0), Some(100.0)));
    let trend = report["trend"]["android.frameP95Ms"].as_array().unwrap();
    assert_eq!(trend.iter().map(|p| p["sha"].as_str().unwrap()).collect::<Vec<_>>(), ["aaa", "bbb"]);
}

#[test]
fn given_a_threshold_above_the_change_when_reported_then_the_metric_is_the_same() {
    let tmp = tempfile::tempdir().unwrap();
    let db = tmp.path().join("history.sqlite");
    seed(tmp.path(), &db, &[("aaa", "2026-12-01T10:00:00Z", 10.0, "11"), ("bbb", "2026-12-02T10:00:00Z", 20.0, "12")]);

    let doc = json_of(&run_wf(&["perf", "report", "--threshold", "150", "--json"], &opts(&db)));

    assert_eq!((doc["summary"]["regressed"].as_i64(), doc["summary"]["same"].as_i64()), (Some(0), Some(2)), "{doc}");
}

#[test]
fn given_a_named_ci_run_and_baseline_when_reported_then_that_run_is_compared_with_that_baseline() {
    let tmp = tempfile::tempdir().unwrap();
    let db = tmp.path().join("history.sqlite");
    seed(tmp.path(), &db, &[("aaa", "2026-12-01T10:00:00Z", 10.0, "11"), ("bbb", "2026-12-02T10:00:00Z", 20.0, "12"), ("ccc", "2026-12-03T10:00:00Z", 40.0, "13")]);
    let first = "ci/11/android/sdk-emulator-480x1040-60hz/tamil-review/2026-12-01T10:00:00Z/aaa".to_string();

    let doc = json_of(&run_wf(&["perf", "report", "--run", "12", "--baseline", &first, "--json"], &opts(&db)));

    assert_eq!((doc["reports"][0]["run"]["app_sha"].as_str(), doc["reports"][0]["baseline"]["app_sha"].as_str()), (Some("bbb"), Some("aaa")), "{doc}");
    assert_eq!(doc["reports"].as_array().unwrap().len(), 1);
}

#[test]
fn given_a_report_when_requested_as_json_then_the_document_has_exactly_the_documented_keys() {
    let tmp = tempfile::tempdir().unwrap();
    let db = tmp.path().join("history.sqlite");
    seed(tmp.path(), &db, &[("aaa", "2026-12-01T10:00:00Z", 10.0, "11"), ("bbb", "2026-12-02T10:00:00Z", 20.0, "12")]);

    let doc = json_of(&run_wf(&["perf", "report", "--journey", "tamil-review", "--platform", "android", "--json"], &opts(&db)));

    assert_eq!(keys(&doc), ["generatedAt", "ok", "reports", "schema", "source", "summary"]);
    assert_eq!((doc["schema"].as_i64(), doc["source"].as_str()), (Some(1), Some(db.to_str().unwrap())));
    assert_eq!(keys(&doc["summary"]), ["improved", "regressed", "same"]);
    let report = &doc["reports"][0];
    assert_eq!(keys(report), ["baseline", "frames", "journey", "platform", "profile", "regressions", "resources", "run", "spans", "trend"]);
    assert_eq!(keys(&report["regressions"][0]), ["baseline", "baseline_perf_run_id", "delta_pct", "metric", "perf_run_id", "value", "verdict"]);
    assert_eq!(keys(&report["trend"]["android.frameP95Ms"][0]), ["recorded_at", "run_id", "sha", "value"]);
    assert!(keys(&report["frames"]).contains(&"metrics"));
}

#[test]
fn given_a_report_when_run_twice_then_the_regressions_are_stored_and_read_back_by_the_store() {
    let tmp = tempfile::tempdir().unwrap();
    let db = tmp.path().join("history.sqlite");
    seed(tmp.path(), &db, &[("aaa", "2026-12-01T10:00:00Z", 10.0, "11"), ("bbb", "2026-12-02T10:00:00Z", 20.0, "12")]);
    let first = run_wf(&["perf", "report", "--json"], &opts(&db));
    let second = run_wf(&["perf", "report", "--json"], &opts(&db));
    assert_eq!((first.exit_code, second.exit_code), (0, 0));

    let stored = ci_database::frame_history::regressions(&db, "ci/12/android/sdk-emulator-480x1040-60hz/tamil-review/2026-12-02T10:00:00Z/bbb").unwrap();

    let mut seen: Vec<(&str, &str)> = stored.iter().map(|r| (r.metric.as_str(), r.verdict.as_str())).collect();
    seen.sort_unstable();
    assert_eq!(seen, [("frame_p95_ms", "regressed"), ("janky_pct", "same")]);
}

#[test]
fn given_no_data_when_reported_then_it_says_what_is_missing_and_the_next_step_and_exits_two() {
    let tmp = tempfile::tempdir().unwrap();
    let missing = run_wf(&["perf", "report"], &opts(&tmp.path().join("none.sqlite")));
    let db = tmp.path().join("history.sqlite");
    seed(tmp.path(), &db, &[("aaa", "2026-12-01T10:00:00Z", 10.0, "11")]);
    let unmatched = run_wf(&["perf", "report", "--run", "99", "--json"], &opts(&db));

    assert_eq!(missing.exit_code, 2, "{}", missing.stderr);
    assert!(missing.stderr.contains("no performance database") && missing.stderr.contains("wf perf history --import"), "{}", missing.stderr);
    assert_eq!(unmatched.exit_code, 2);
    let error = json_of(&unmatched);
    assert_eq!(error["ok"], false);
    assert!(error["error"].as_str().unwrap().contains("no performance runs for --run 99"), "{error}");
}

#[test]
fn given_a_database_without_runs_when_reported_then_the_report_is_written_with_none() {
    let tmp = tempfile::tempdir().unwrap();
    let (db, out) = (tmp.path().join("history.sqlite"), tmp.path().join("report.json"));
    assert_eq!(run_wf(&["perf", "history"], &opts(&db)).exit_code, 0);

    let run = run_wf(&["perf", "report", "--out", out.to_str().unwrap(), "--json"], &opts(&db));

    assert_eq!(run.exit_code, 0, "{}", run.stderr);
    let written: Value = serde_json::from_str(&std::fs::read_to_string(&out).unwrap()).unwrap();
    assert_eq!((&written["ok"], &written["reports"]), (&json!(true), &json!([])));
}

#[test]
fn given_an_unknown_baseline_when_reported_then_it_names_the_run_and_exits_two() {
    let tmp = tempfile::tempdir().unwrap();
    let db = tmp.path().join("history.sqlite");
    seed(tmp.path(), &db, &[("aaa", "2026-12-01T10:00:00Z", 10.0, "11")]);

    let run = run_wf(&["perf", "report", "--baseline", "nope", "--json"], &opts(&db));

    assert_eq!(run.exit_code, 2);
    assert!(json_of(&run)["error"].as_str().unwrap().contains("baseline run nope is not in the database"));
}

#[test]
fn given_an_out_path_when_reported_then_the_file_holds_the_same_document_the_run_prints() {
    let tmp = tempfile::tempdir().unwrap();
    let db = tmp.path().join("history.sqlite");
    seed(tmp.path(), &db, &[("aaa", "2026-12-01T10:00:00Z", 10.0, "11"), ("bbb", "2026-12-02T10:00:00Z", 20.0, "12")]);
    let out = tmp.path().join("site/perf/report.json");

    let run = run_wf(&["perf", "report", "--out", out.to_str().unwrap(), "--json"], &opts(&db));

    assert_eq!(run.exit_code, 0, "{}{}", run.stdout, run.stderr);
    let written: Value = serde_json::from_slice(&std::fs::read(&out).unwrap()).unwrap();
    assert_eq!(written, json_of(&run));
    assert_eq!(written["summary"]["regressed"].as_i64(), Some(1));
    assert!(!out.with_extension("json.tmp").exists());
}

#[test]
fn given_no_data_when_reported_with_out_then_no_file_is_written() {
    let tmp = tempfile::tempdir().unwrap();
    let out = tmp.path().join("report.json");

    let run = run_wf(&["perf", "report", "--out", out.to_str().unwrap()], &opts(&tmp.path().join("none.sqlite")));

    assert_eq!(run.exit_code, 2);
    assert!(!out.exists());
}
