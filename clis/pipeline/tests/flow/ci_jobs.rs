//! `wf ci plan jobs`, `wf ci run` and `wf ci plan report` through the built binary: which targets of a run get a job, what a job leaves about them, and
//! how the two compare. The build engine and the shared store are doubles.
use crate::support::otlp::gauges;
use crate::support::workspace::{target, Workspace};
use crate::support::{last_json, MockReply, MockServer, RunResult};
use serde_json::{json, Value};

const KEY: &str = "0707070707070707070707070707070707070707070707070707070707070707";

fn rows(db: &str, sql: &str) -> Vec<Value> {
    wf_bucket::ci_db::Connection::open(std::path::Path::new(db)).unwrap().query(sql).unwrap()
}

fn plan_jobs(w: &Workspace, store: &MockServer) -> (RunResult, Value, String) {
    let _ = std::fs::remove_file(w.path("gh-output"));
    let result = w.wf(
        &["ci", "plan", "jobs", "--plan-file", &w.path("plan.json"), "--db-file", &w.path("none.sqlite"), "--github-output"],
        &[("GITHUB_OUTPUT", w.path("gh-output")), ("WF_CACHE_DEFAULT", "blob".into()), ("BUILD_CACHE_READ_PAR_URL", format!("http://127.0.0.1:{}/", store.port))],
    );
    (result, serde_json::from_str(&w.read("plan.json")).unwrap_or(Value::Null), w.read("gh-output"))
}

fn planned(plan: &Value) -> Vec<&str> {
    plan["targets"].as_array().unwrap().iter().map(|target| target["id"].as_str().unwrap()).collect()
}

fn page_test() -> Value {
    target("e2e-page:e2e-browser", json!({"hash": "44", "suite": "e2e", "after": "web-export"}))
}

#[test]
fn given_targets_that_passed_with_the_same_inputs_when_a_run_is_planned_then_only_the_others_get_a_job() {
    // Given a shared store that holds a pass of the check and of the browser test, and none of the flow test
    let w = Workspace::new("wf-ci-plan-", vec![target("app:lint", json!({"hash": "11", "suite": "lint"})), target("app:test:flow", json!({"hash": "22", "tools": ["rust"]})), page_test()]);
    let store = MockServer::start(None);
    store.routes(&[("HEAD /nx/g0/11", MockReply::text(200, "")), ("HEAD /nx/g0/44", MockReply::text(200, ""))]);
    // When the run is planned
    let (result, plan, outputs) = plan_jobs(&w, &store);
    // Then the plan holds the flow test with its hash and names what passed, and only the tests have a job, with what it needs installed
    assert_eq!(result.exit_code, 0, "{}{}", result.stdout, result.stderr);
    assert_eq!((planned(&plan), &plan["targets"][0]["hash"]), (vec!["app:test:flow"], &json!("22")));
    assert_eq!(plan["saved"], json!(["app:lint", "e2e-page:e2e-browser"]));
    for line in ["tests=true", r#"tests_matrix={"include":[{"job":"tests 1/1","tools":["rust"]}]}"#, "browser=false", r#"browser_matrix={"include":[]}"#] {
        assert!(outputs.lines().any(|l| l == line), "{line}: {outputs}");
    }

    // When the commit asks for its browser tests to run fresh, Then the saved pass of the browser test no longer counts
    w.commit("again\n\nE2E-Fresh: browser");
    let (_, plan, outputs) = plan_jobs(&w, &store);
    assert_eq!((planned(&plan), outputs.contains("browser=true\n")), (vec!["app:test:flow", "e2e-page:e2e-browser"], true));
}

#[test]
fn given_a_target_that_ran_before_when_a_run_is_planned_and_merged_then_the_database_says_which_file_made_it_run_again() {
    // Given a target that passed at the first commit, a file it reads that changed after it, and one that has a saved pass
    let mut flow = target("app:test:flow", json!({"hash": "22"}));
    flow["files"] = json!([1]);
    let w = Workspace::new("wf-ci-plan-why-", vec![flow, target("app:lint", json!({"hash": "11", "suite": "lint"}))]);
    let first = w.git(&["rev-parse", "HEAD"]);
    w.write("repo/graph.json", &w.read("repo/graph.json").replace(r#""files":["package.json"]"#, r#""files":["package.json","src/app.ts"]"#));
    w.write("repo/src/app.ts", "export const changed = true;\n");
    w.commit("second");
    let (history, local) = (w.path("history.sqlite"), w.path("rows.sqlite"));
    let task = wf_bucket::ci_db::LedgerTask { run: "1".into(), sha: first.clone(), ts: 1, job: "tests 1/1".into(), task: "app:test:flow".into(), hash: "21".into(), outcome: "ran".into(), ms: 90_000, passed: true, ..Default::default() };
    wf_bucket::ci_db::record_tasks_at(std::path::Path::new(&history), &[task]).unwrap();
    let store = MockServer::start(None);
    store.routes(&[("HEAD /nx/g0/11", MockReply::text(200, ""))]);
    // When a hosted job plans the run and the report job merges what it kept
    let env = [("WF_CACHE_DEFAULT", "blob".to_string()), ("BUILD_CACHE_READ_PAR_URL", format!("http://127.0.0.1:{}/", store.port)), ("WF_CI_DB", local.clone()), ("GITHUB_RUN_ID", "777".to_string())];
    let planned = w.wf(&["ci", "plan", "jobs", "--db-file", &history], &env);
    let merged = w.wf(&["ci", "db", "merge", "--db-file", &history, &local], &env);
    assert_eq!((planned.exit_code, merged.exit_code), (0, 0), "{}{}{}{}", planned.stdout, planned.stderr, merged.stdout, merged.stderr);
    // Then a person can ask for the decisions by their readable name: the changed file for the one that runs, the earlier pass for the other
    let asked = w.wf(&["ci", "db", "query", "--db-file", &history, "SELECT target, decision, why, changed, job, seconds FROM plan_targets WHERE run_id = '777' ORDER BY target"], &env);
    let why = format!("1 file it reads changed since {}", &first[..9]);
    assert_eq!(last_json(&asked)["rows"], json!([
        {"target": "app:lint", "decision": "saved", "why": "an earlier pass had the same inputs", "changed": "", "job": null, "seconds": null},
        {"target": "app:test:flow", "decision": "run", "why": why, "changed": "src/app.ts", "job": "tests 1/1", "seconds": 90},
    ]), "{}{}", asked.stdout, asked.stderr);
}

#[test]
fn given_a_target_that_leaves_out_what_it_needs_when_a_run_is_planned_then_planning_fails_and_names_it() {
    // Given a target that does not say which tools it needs, and one that needs a tool no job installs
    for (tools, said) in [(Value::Null, "app:flow lacks `tools`"), (json!(["watchman"]), "app:flow needs watchman")] {
        let w = Workspace::new("wf-ci-plan-undeclared-", vec![target("app:lint", json!({"suite": "lint"})), target("app:flow", json!({"tools": tools}))]);
        let store = MockServer::start(None);
        // When the run is planned
        let (result, plan, _) = plan_jobs(&w, &store);
        // Then it fails, says which target and what, and leaves no plan
        let error = last_json(&result)["error"].as_str().unwrap_or_default().to_string();
        assert!(result.exit_code == 1 && error.contains(said) && !error.contains("app:lint"), "{error}{}", result.stderr);
        assert_eq!(plan, Value::Null);
    }
}

#[test]
fn given_a_store_that_is_down_when_a_run_is_planned_then_planning_fails_and_no_plan_is_left() {
    // Given a shared store that answers every question with an error
    let w = Workspace::new("wf-ci-plan-down-", vec![target("app:typecheck", json!({"suite": "typecheck"}))]);
    let store = MockServer::start(None);
    store.queue(vec![MockReply::text(503, "down")], true);
    // When the run is planned
    let (result, plan, outputs) = plan_jobs(&w, &store);
    // Then it fails instead of running everything
    assert_eq!((result.exit_code, last_json(&result)["ok"].clone(), plan, outputs.as_str()), (1, json!(false), Value::Null, ""), "{}{}", result.stdout, result.stderr);
}

#[test]
fn given_a_job_of_the_plan_when_it_runs_then_its_targets_and_their_tests_are_rows_the_report_compares_with_the_plan() {
    // Given a job of three targets: a check of 2 s that passes under another hash than planned, a suite with a slow, a timed and a failed test, and
    // a target that is replayed; and a target of another job
    let suite = json!({"suite": "flow", "fails": true, "prints": ["     Running tests/flow.rs (target/debug/deps/flow-0a1b)", "running 4 tests", "test suite::quick ... ok", "sleep", "test suite::waited ... ok", "test suite::reported ... ok <12.500s>", "test suite::broken ... FAILED"]});
    let w = Workspace::new("wf-ci-run-", vec![target("app:typecheck", json!({"suite": "typecheck", "ms": 2000, "hashInJob": "other"})), target("app:flow", suite), target("lib:unit", json!({"replayed": true})), target("lib:other", json!({}))]);
    let plan = w.plan(&[("tests 1/2", &["app:typecheck", "app:flow", "lib:unit"]), ("tests 2/2", &["lib:other"])]);
    let (local, sealed) = (w.path("rows.sqlite"), w.path("ci.sealed"));
    let source = MockServer::start(None);
    let env = [
        ("WF_CI_DB", local.clone()), ("CI_DB_KEY", KEY.to_string()), ("GITHUB_RUN_ID", "777".to_string()), ("GITHUB_SHA", "abc1234".to_string()),
        ("GITHUB_JOB", "tests".to_string()), ("WF_CI_JOB_NAME", "tests 1/2".to_string()), ("WF_CI_METRICS_BASE", format!("http://127.0.0.1:{}", source.port)),
    ];

    // When the job runs
    let r = w.wf(&["ci", "run", "--job", "tests 1/2", "--plan", &plan], &env);

    // Then it ran exactly its targets, says which failed, and what they printed is on stderr
    assert_eq!((r.exit_code, w.asked()), (1, vec!["app:typecheck app:flow lib:unit fresh=false sha=".to_string()]), "{}{}", r.stdout, r.stderr);
    let out = last_json(&r);
    assert_eq!((&out["ran"], &out["replayed"], &out["failed"]), (&json!(2), &json!(1), &json!(["app:flow"])), "{out}");
    assert!(r.stderr.contains("app: test suite::quick ... ok"), "{}", r.stderr);

    // And each target is one row under the job's name with its suite, its outcome and its time
    let units = rows(&local, "SELECT JOB, STAGE, UNIT, OUTCOME, MS FROM CI_UNIT ORDER BY UNIT");
    let unit = |id: &str, suite: &str, outcome: &str, ms: i64| json!({"job": "tests 1/2", "stage": suite, "unit": id, "outcome": outcome, "ms": ms});
    assert_eq!(units, [unit("app:flow", "flow", "failed", 5), unit("app:typecheck", "typecheck", "ran", 2000), unit("lib:unit", "unit", "hit", 0)]);

    // And the test that failed, the one that took a second and the one that says its own time are rows; the quick one is not
    let tests = rows(&local, "SELECT STAGE, UNIT, SUITE, TEST, MS, OUTCOME, BASIS FROM CI_TEST ORDER BY TEST");
    assert_eq!(tests.iter().map(|t| t["test"].as_str().unwrap()).collect::<Vec<_>>(), ["suite::broken", "suite::reported", "suite::waited"], "{tests:?}");
    assert!(tests.iter().all(|t| t["stage"] == "flow" && t["unit"] == "app:flow" && t["suite"] == "flow"), "{tests:?}");
    assert_eq!((&tests[0]["outcome"], &tests[1]["ms"], &tests[1]["basis"]), (&json!("failed"), &json!(12500), &json!("reported")));
    assert_eq!(tests[2]["basis"], "gap", "{tests:?}");

    // And the metrics source got the time of the target over 2 s and of the test over 10 s
    let seen = gauges(&source.requests());
    let sent = |metric: &str| seen.iter().filter(|g| g.metric == metric).map(|g| (g.scope.as_str(), g.name.as_str(), g.value)).collect::<Vec<_>>();
    assert_eq!(sent("ci.unit.duration_s"), [("typecheck", "app:typecheck", 2.0)]);
    assert_eq!(sent("ci.test.duration_s"), [("flow", "app:flow::suite::reported", 12.5)]);

    // When the rows are merged into the shared database and the plan is compared with them
    let merged = w.wf(&["ci", "db", "merge", "--db-file", &sealed, &local], &env);
    assert_eq!(merged.exit_code, 0, "{}{}", merged.stdout, merged.stderr);
    let report = w.wf(&["ci", "plan", "report", "--plan", &plan, "--db-file", &sealed], &env);
    // Then the job that ran has its time beside the expected one, and the target that read something else in its job is named
    let out = last_json(&report);
    assert_eq!(report.exit_code, 0, "{}{}", report.stdout, report.stderr);
    assert_eq!(out["jobs"], json!([{"job": "tests 1/2", "expectedSeconds": 10, "actualSeconds": 2}, {"job": "tests 2/2", "expectedSeconds": 10, "actualSeconds": null}]));
    assert_eq!(out["hashedDifferently"], json!(["app:typecheck"]));
    assert!(report.stderr.contains("::warning title=hash differs from the plan::app:typecheck"), "{}", report.stderr);
}

#[test]
fn given_a_browser_job_when_it_runs_then_its_tests_know_the_commit_and_one_summary_lists_their_recordings() {
    // Given a browser test that leaves a recording where it is told to
    let mut page = page_test();
    page["runs"] = json!("page.mjs");
    let w = Workspace::new("wf-ci-run-browser-", vec![page]);
    w.write("repo/page.mjs", "import { mkdirSync, writeFileSync } from 'node:fs';\nmkdirSync(`${process.env.WF_E2E_OUT}/page`, { recursive: true });\nwriteFileSync(`${process.env.WF_E2E_OUT}/page/summary.json`, JSON.stringify({ ok: true, units: [{ test: 'page', verdict: 'pass' }] }));\n");
    let plan = w.plan(&[("browser 1/1", &["e2e-page:e2e-browser"])]);
    // When its job runs
    let r = w.wf(&["ci", "run", "--job", "browser 1/1", "--plan", &plan, "--out", &w.path("runs")], &[]);
    // Then the test got the planned commit and the summary holds its recording
    assert_eq!((r.exit_code, w.asked()), (0, vec!["e2e-page:e2e-browser fresh=false sha=abc1234".to_string()]), "{}{}", r.stdout, r.stderr);
    let summary: Value = serde_json::from_str(&w.read("runs/summary.json")).unwrap();
    assert_eq!((&summary["ok"], &summary["units"]), (&json!(true), &json!([{"test": "page", "verdict": "pass", "cached": false}])));
}

#[test]
fn given_a_machine_without_a_job_database_when_a_job_runs_then_nothing_is_recorded_and_it_does_not_fail() {
    // Given a run by hand
    let w = Workspace::new("wf-ci-run-off-", vec![target("app:unit", json!({}))]);
    let plan = w.plan(&[("tests 1/1", &["app:unit"])]);
    // When the job runs, and one the plan does not have
    let r = w.wf(&["ci", "run", "--job", "tests 1/1", "--plan", &plan], &[]);
    let stray = w.wf(&["ci", "run", "--job", "tests 2/1", "--plan", &plan], &[]);
    // Then the first passes in silence and the second says what is wrong
    assert_eq!((r.exit_code, r.stderr.contains("not recorded")), (0, false), "{}{}", r.stdout, r.stderr);
    assert_eq!((stray.exit_code, &last_json(&stray)["error"]), (1, &json!("the plan has no job tests 2/1")));
}

#[test]
fn given_tests_of_what_is_deployed_when_run_by_hand_then_each_is_told_its_services_commit_every_time_and_hosted_ci_is_refused() {
    // Given a test of a deployment whose build leaves an executable that records the revisions it is told
    let probe = json!({"kind": "deployment", "suite": null, "runs": "build.mjs", "deployment": {"crate": "orca-serve", "dir": "svc", "owner": "crate-orca-serve"}});
    let w = Workspace::new("wf-deployed-", vec![target("crate-orca-serve:cargo-build-deployment-probe-orca-serve", probe)]);
    w.write("repo/svc/.keep", "");
    w.write("repo/build.mjs", r#"import { mkdirSync, writeFileSync } from 'node:fs';
mkdirSync('.agents/tmp/deployment-probes', { recursive: true });
writeFileSync('.agents/tmp/deployment-probes/orca-serve', '#!/bin/sh\necho "$WF_EXPECTED_REVISIONS $*" >> "$PROBE_LOG"\ntest -z "$PROBE_FAIL"\n', { mode: 0o755 });
"#);
    let sha = w.git(&["rev-parse", "HEAD"]);
    let verify = |env: &[(&str, &str)]| {
        let mut all = vec![("GITHUB_ACTIONS", String::new()), ("PROBE_LOG", w.path("probe.log"))];
        all.extend(env.iter().map(|(k, v)| (*k, v.to_string())));
        w.wf(&["test", "deployed"], &all)
    };
    // When it runs, Then the test is told the commit its service should run
    let passed = verify(&[]);
    assert_eq!((passed.exit_code, &last_json(&passed)["tests"][0]["ok"]), (0, &json!(true)), "{}{}", passed.stdout, passed.stderr);
    assert_eq!(w.read("probe.log").trim(), format!("{} --ignored --test-threads=1", json!({"orca-serve": sha})));
    // When the service breaks with nothing changed here, Then the earlier pass does not count
    let failed = verify(&[("PROBE_FAIL", "1")]);
    assert_eq!((failed.exit_code, w.read("probe.log").lines().count()), (1, 2), "{}{}", failed.stdout, failed.stderr);
    // When hosted CI asks, Then nothing is built
    w.asked();
    let hosted = verify(&[("GITHUB_ACTIONS", "true")]);
    assert_eq!((hosted.exit_code, w.asked().len()), (1, 0), "{}", hosted.stdout);
}
