//! The tests section: per kind the runs' counts joined to the CI job and step of each unit, each test's time and outcome per run, and the failing, newly failing and flaky lists.
use ci_store::domain::breakdown::CiReportChild;
use ci_store::domain::records::{CiRun, CiTest, CiTestStep, CiTestTotal};
use ci_store::domain::report::{CiReportJob, CiReportRun, CiReportStep};
use ci_store::domain::tests_report::{tests_report, CiTestKindReport, MAX_TESTS};

fn run(id: &str, sha: &str, ts: i64) -> CiReportRun {
    let bare = CiRun { run_id: id.into(), workflow: None, wall_s: None, runner_s: None, peak_jobs: None, avg_jobs: None, queue_s_total: None, queue_s_max: None, jobs: None, critical_path_job: None, critical_path_s: None, parallel_efficiency: None, baseline_run_id: None, suggestion: None };
    let child = CiReportChild { name: "mla-tamagui".into(), stage: "flow".into(), started_ms: 1_000_000, ended_ms: 1_090_000, outcome: "ran".into() };
    let step = CiReportStep { step_no: 7, name: "Run the flow tests".into(), started: Some(999), completed: Some(1100), duration_s: Some(101.0), conclusion: Some("success".into()), idle_s: None, saturated_s: None, commands: vec![], children: Some(vec![child]) };
    CiReportRun { run: bare, sha: sha.into(), ts, jobs: vec![CiReportJob { job: "tests 3/6".into(), secs: 100, conclusion: Some("success".into()), ts, steps: vec![step] }], commands_kept: true }
}

fn test(run: &str, name: &str, ms: i64, outcome: &str) -> CiTest {
    CiTest { run_id: run.into(), job: "tests 3/6".into(), stage: "flow".into(), unit: "mla-tamagui".into(), suite: "CI home".into(), test: name.into(), ms, outcome: outcome.into(), basis: "reported".into(), failure: None, location: None, stack: None }
}

fn flow(runs: &[CiReportRun], tests: &[CiTest], steps: &[CiTestStep], totals: &[CiTestTotal]) -> CiTestKindReport {
    tests_report(runs, tests, steps, totals).kinds.into_iter().find(|k| k.kind == "flow").expect("a flow kind")
}

#[test]
fn given_flow_rows_named_by_their_stage_when_reported_then_each_run_counts_them_under_the_ci_job_and_step_that_ran_their_unit() {
    let runs = [run("2", "b", 200), run("1", "a", 100)];
    let tests = [test("2", "given a run", 900, "ok"), test("2", "given a failure", 400, "failed"), test("1", "given a run", 700, "ok")];

    let flow = flow(&runs, &tests, &[], &[]);

    let newest = &flow.runs[0];
    assert_eq!((newest.run_id.as_str(), newest.passed, newest.failed, newest.counted.as_str(), newest.ms), ("2", 1, 1, "rows", 90_000));
    assert_eq!((newest.jobs[0].job.as_str(), newest.jobs[0].failed), ("tests 3/6", 1));
    assert_eq!((newest.places[0].step_no, newest.places[0].step.as_deref()), (Some(7), Some("Run the flow tests")));
    let entry = flow.tests.iter().find(|t| t.test == "given a run").unwrap();
    assert_eq!((entry.key.as_str(), entry.ms.clone(), entry.outcomes.as_str(), entry.p50_ms), ("mla-tamagui / CI home / given a run", vec![Some(900), Some(700)], "pp", 700));
}

#[test]
fn given_a_test_that_failed_only_in_the_newest_run_when_reported_then_it_is_failing_and_newly_failing_with_its_message_location_and_stack() {
    let runs = [run("3", "c", 300), run("2", "b", 200), run("1", "a", 100)];
    let long = "x".repeat(2000);
    let failed = CiTest { failure: Some(long), location: Some("ui/a.flow.test.tsx:42".into()), stack: Some("l1\nl2\nl3\nl4\nl5\nl6\nl7".into()), ..test("3", "given a failure", 400, "failed") };
    let old_failure = test("3", "given an old failure", 300, "failed");
    let tests = [failed, old_failure, test("2", "given a failure", 380, "ok"), test("2", "given an old failure", 300, "failed")];

    let flow = flow(&runs, &tests, &[], &[]);

    assert_eq!(flow.failing, ["mla-tamagui / CI home / given a failure", "mla-tamagui / CI home / given an old failure"]);
    assert_eq!(flow.newly_failing, ["mla-tamagui / CI home / given a failure"]);
    let failure = flow.tests.iter().find(|t| t.test == "given a failure").unwrap().failure.clone().unwrap();
    assert_eq!((failure.run_id.as_str(), failure.message.len(), failure.location.as_deref(), failure.stack.unwrap().lines().count()), ("3", 600, Some("ui/a.flow.test.tsx:42"), 5));
}

#[test]
fn given_a_test_that_failed_and_then_passed_on_one_commit_when_reported_then_it_is_flaky_and_a_pass_on_another_commit_is_not() {
    let runs = [run("3", "same", 300), run("2", "same", 200), run("1", "other", 100)];
    let tests = [test("3", "given a flake", 500, "ok"), test("2", "given a flake", 500, "failed"), test("3", "given a fix", 500, "ok"), test("1", "given a fix", 500, "failed")];

    let flow = flow(&runs, &tests, &[], &[]);

    assert_eq!(flow.flaky.len(), 1);
    let flake = &flow.flaky[0];
    assert_eq!((flake.key.as_str(), flake.sha.as_str(), flake.failed_run.as_str(), flake.passed_run.as_str()), ("mla-tamagui / CI home / given a flake", "same", "2", "3"));
}

#[test]
fn given_the_binaries_counts_when_reported_then_the_run_counts_every_test_from_them_and_says_so() {
    let runs = [run("1", "a", 100)];
    let total = CiTestTotal { run_id: "1".into(), job: "tests 3/6".into(), stage: "flow".into(), unit: "mla-tamagui".into(), suite: "vitest".into(), passed: 412, failed: 2, skipped: 3, ms: Some(80_000) };

    let flow = flow(&runs, &[test("1", "given a run", 900, "ok")], &[], &[total]);

    let r = &flow.runs[0];
    assert_eq!((r.passed, r.failed, r.skipped, r.counted.as_str()), (412, 2, 3, "totals"));
}

#[test]
fn given_an_e2e_test_with_steps_in_two_runs_when_reported_then_it_carries_the_newest_runs_steps_in_order() {
    let mut runs = [run("2", "b", 200), run("1", "a", 100)];
    for r in runs.iter_mut() {
        r.jobs[0].steps[0].children = Some(vec![CiReportChild { name: "editor-typing".into(), stage: "e2e".into(), started_ms: 1_000_000, ended_ms: 1_060_000, outcome: "ran".into() }]);
    }
    let e2e = |run: &str| CiTest { stage: "e2e".into(), unit: "editor-typing".into(), suite: "e2e/editor-typing.lua".into(), test: "editor-typing".into(), ..test(run, "", 60_000, "ok") };
    let step = |run: &str, idx: i64, name: &str| CiTestStep { run_id: run.into(), job: "browser 1/4".into(), stage: "e2e".into(), unit: "editor-typing".into(), suite: "e2e/editor-typing.lua".into(), test: "editor-typing".into(), idx, name: name.into(), t0_ms: idx * 1000, ms: 900, outcome: "ok".into() };

    let report = tests_report(&runs, &[e2e("2"), e2e("1")], &[step("2", 1, "type"), step("2", 0, "open"), step("1", 0, "old")], &[]);

    let kind = report.kinds.iter().find(|k| k.kind == "e2e").unwrap();
    let entry = &kind.tests[0];
    assert_eq!(entry.steps_run.as_deref(), Some("2"));
    assert_eq!(entry.steps.as_ref().unwrap().iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["open", "type"]);
    assert!(report.kinds.iter().all(|k| k.kind != "integration"));
}

#[test]
fn given_a_row_of_every_suite_ci_records_when_reported_then_each_kind_of_test_is_in_the_section_and_the_checks_are_not() {
    let runs = [run("1", "a", 100)];
    let tests: Vec<CiTest> = ["unit", "typecheck", "e2e", "lint", "flow", "build", "integration"].map(|suite| CiTest { stage: suite.into(), ..test("1", "given a run", 900, "ok") }).into();

    let report = tests_report(&runs, &tests, &[], &[]);

    assert_eq!(report.kinds.iter().map(|k| k.kind.as_str()).collect::<Vec<_>>(), ["flow", "integration", "e2e", "unit"]);
}

#[test]
fn given_more_tests_than_the_document_keeps_when_reported_then_the_failing_ones_stay_and_the_slowest_fill_the_rest() {
    let runs = [run("1", "a", 100)];
    let mut tests: Vec<CiTest> = (0..MAX_TESTS as i64 + 50).map(|i| test("1", &format!("t{i}"), 1000 + i, "ok")).collect();
    tests.push(test("1", "a fast failure", 1, "failed"));

    let flow = flow(&runs, &tests, &[], &[]);

    assert_eq!(flow.tests.len(), MAX_TESTS);
    assert!(flow.tests.iter().any(|t| t.test == "a fast failure"));
    assert!(flow.tests.iter().all(|t| t.test != "t0"));
}
