//! The rows of what a job runs (`CI_UNIT`): `wf ci progress` on that runner names the target a job is in, and a cargo timing page becomes a row per crate.
//! The Actions API is a stub.
use crate::support::workspace::Workspace;
use crate::support::{last_json, MockReply, MockServer};
use serde_json::{json, Value};

fn rows(db: &std::path::Path, sql: &str) -> Vec<Value> {
    ci_database::ci_db::Connection::open(db).unwrap().query(sql).unwrap()
}

#[test]
fn a_run_that_is_going_names_the_unit_its_job_is_in_when_asked_on_that_runner() {
    // Given a run with one running flow-tests job, and a job-local database that holds a unit started 90 s before and one that ended
    let run = json!({"id": 77, "status": "in_progress", "conclusion": null, "created_at": "2026-11-19T10:00:00Z", "head_sha": "abc", "workflow_id": 5, "head_branch": "dev"});
    let running = json!({"id": 1, "name": "run / flow-tests (3/6)", "status": "in_progress", "conclusion": null, "created_at": "2026-11-19T10:00:00Z", "started_at": "2026-11-19T10:00:02Z", "completed_at": null,
        "steps": [{"name": "Flow tests", "status": "in_progress", "conclusion": null, "started_at": "2026-11-19T10:03:03Z", "completed_at": null}]});
    let server = MockServer::start(None);
    server.routes(&[
        ("GET /repos/o/r/actions/runs/77", MockReply::json(200, run)),
        ("GET /repos/o/r/actions/runs/77/jobs?per_page=100&page=1", MockReply::json(200, json!({"total_count": 1, "jobs": [running]}))),
        ("GET /repos/o/r/actions/workflows/5/runs?branch=dev&status=success&per_page=1", MockReply::json(200, json!({"workflow_runs": []}))),
    ]);
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("rows.sqlite");
    let conn = ci_database::ci_db::open_ledger(&db).unwrap();
    let at = 1_795_082_400_000i64;
    let started = at + 8 * 60_000 - 90_000;
    conn.execute_batch(&format!(
        "INSERT INTO CI_UNIT VALUES ('77','flow-tests','flow-tests','crate-pipeline',{started},NULL,NULL,'running');
         INSERT INTO CI_UNIT VALUES ('77','flow-tests','flow-tests','crate-wf',{at},{at},1000,'ran');"
    ))
    .unwrap();
    drop(conn);

    // When the progress is read at 10:08:00 on that runner
    let wf = |extra: &[(&str, &str)]| {
        let mut env = vec![("GITHUB_TOKEN", "flowtesttoken-0123456789"), ("GITHUB_REPOSITORY", "o/r"), ("WF_CI_NOW", "2026-11-19T10:08:00Z"), ("NO_PROXY", "127.0.0.1"), ("no_proxy", "127.0.0.1")];
        env.extend(extra.iter().cloned());
        let api = format!("http://127.0.0.1:{}", server.port);
        env.push(("GITHUB_API_URL", &api));
        let mut opts = crate::support::RunOpts::default();
        for (k, v) in env {
            opts = opts.env(k, v);
        }
        crate::support::run_wf(&["ci", "progress", "--run", "77"], &opts)
    };
    let r = wf(&[("WF_CI_DB", &db.display().to_string())]);

    // Then the view lists the running unit with how long it has run, and the job row carries it; the finished unit is not listed
    assert_eq!(r.exit_code, 0, "{}{}", r.stdout, r.stderr);
    let p = last_json(&r)["progress"].clone();
    assert_eq!(p["running_units"].as_array().unwrap().len(), 1, "{p}");
    assert_eq!((p["running_units"][0]["unit"].clone(), p["running_units"][0]["running_s"].clone()), (json!("crate-pipeline"), json!(90)), "{p}");
    assert_eq!(p["open"][0]["unit"], json!("crate-pipeline"), "{p}");

    // And on a machine with no job database the view has no running units
    let elsewhere = wf(&[("WF_CI_DB", "off")]);
    assert_eq!(last_json(&elsewhere)["progress"]["running_units"], json!([]), "{}", elsewhere.stdout);
}

#[test]
fn a_cargo_timing_page_becomes_one_unit_per_crate_under_the_build_job() {
    // Given cargo's timing page of a build that began at 1 000 000 ms, with a crate of 30 s and one of a tenth of a second, and a job-local database
    let w = Workspace::new("wf-flow-compile-timings-", vec![]);
    let dir = tempfile::tempdir().unwrap();
    let local = dir.path().join("rows.sqlite");
    let page = dir.path().join("cargo-timing.html");
    std::fs::write(&page, "<script>const UNIT_DATA = [{\"name\":\"pipeline\",\"start\":2.0,\"duration\":30.0},{\"name\":\"tiny\",\"start\":0.0,\"duration\":0.1}];</script>").unwrap();
    let env = vec![("WF_CI_DB", local.display().to_string()), ("GITHUB_RUN_ID", "778".to_string()), ("WF_CI_JOB_NAME", "wf-build (arm64)".to_string())];

    // When the page is recorded
    let r = w.wf(&["ci", "compile-timings", &page.display().to_string(), "--started-ms", "1000000"], &env);

    // Then the 30 s crate is one span of the build job and stage at its place in time, and the tiny crate is left out
    assert_eq!(r.exit_code, 0, "{}{}", r.stdout, r.stderr);
    assert_eq!(last_json(&r)["slowest"], json!([{"crate": "pipeline", "s": 30.0}]));
    let units = rows(&local, "SELECT RUN_ID, JOB, STAGE, UNIT, STARTED_MS, ENDED_MS, MS, OUTCOME FROM CI_UNIT");
    assert_eq!(units, vec![json!({"run_id": "778", "job": "wf-build (arm64)", "stage": "wf-build", "unit": "crate-pipeline", "started_ms": 1002000, "ended_ms": 1032000, "ms": 30000, "outcome": "ran"})]);
}
