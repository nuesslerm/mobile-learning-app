//! A step's breakdown: units joined to the one step that holds them, their aggregate over the window, and the long steps left without one.
use ci_store::domain::breakdown::{attach_units, uncovered, LONG_STEP_S};
use ci_store::domain::records::{CiRun, CiUnit};
use ci_store::domain::report::{step_aggregates, CiReportJob, CiReportRun, CiReportStep};

fn step(no: i64, name: &str, started: i64, completed: i64) -> CiReportStep {
    CiReportStep { step_no: no, name: name.into(), started: Some(started), completed: Some(completed), duration_s: Some((completed - started) as f64), conclusion: Some("success".into()), idle_s: None, saturated_s: None, commands: vec![], children: None }
}

fn job(name: &str, steps: Vec<CiReportStep>) -> CiReportJob {
    CiReportJob { job: name.into(), secs: 0, conclusion: Some("success".into()), ts: 100, steps }
}

fn run(id: &str, ts: i64, jobs: Vec<CiReportJob>) -> CiReportRun {
    let bare = CiRun { run_id: id.into(), workflow: None, wall_s: None, runner_s: None, peak_jobs: None, avg_jobs: None, queue_s_total: None, queue_s_max: None, jobs: None, critical_path_job: None, critical_path_s: None, parallel_efficiency: None, baseline_run_id: None, suggestion: None };
    CiReportRun { run: bare, sha: String::new(), ts, jobs, commands_kept: true }
}

fn unit(run: &str, job: &str, stage: &str, name: &str, started_s: i64, ended_s: i64) -> CiUnit {
    CiUnit { run_id: run.into(), job: job.into(), stage: stage.into(), unit: name.into(), started_ms: started_s * 1000, ended_ms: Some(ended_s * 1000), ms: Some((ended_s - started_s) * 1000), outcome: "ran".into() }
}

fn children(run: &CiReportRun, job: &str, step: &str) -> Vec<String> {
    let s = run.jobs.iter().find(|j| j.job == job).unwrap().steps.iter().find(|s| s.name == step).unwrap();
    s.children.iter().flatten().map(|c| c.name.clone()).collect()
}

#[test]
fn given_units_named_by_their_job_when_attached_then_each_sits_under_the_step_whose_window_holds_it() {
    let mut runs = vec![run("1", 100, vec![job("iOS simulator sample 1", vec![step(1, "Boot", 1000, 1400), step(2, "Run learner journeys", 1400, 3400)])])];
    let units = [unit("1", "iOS simulator sample 1", "ios-e2e-tests", "tamil-native-case-trace", 2000, 2200), unit("1", "iOS simulator sample 1", "ios-e2e-tests", "leetcode-native-case-search", 1401, 1490)];

    attach_units(&mut runs, &units);

    assert_eq!(children(&runs[0], "iOS simulator sample 1", "Run learner journeys"), ["leetcode-native-case-search", "tamil-native-case-trace"]);
    assert!(runs[0].jobs[0].steps[0].children.is_none());
}

#[test]
fn given_parallel_shards_and_units_named_only_by_stage_when_attached_then_a_unit_two_shards_could_hold_is_left_out() {
    let shard = |n: i64, end: i64| job(&format!("integration-tests ({n}/2)"), vec![step(5, "Integration tests", 1000, end)]);
    let mut runs = vec![run("1", 100, vec![shard(1, 1600), shard(2, 1300)])];
    let units = [unit("1", "integration-tests", "integration-tests", "both-fit", 1010, 1200), unit("1", "integration-tests", "integration-tests", "only-shard-1", 1350, 1590)];

    attach_units(&mut runs, &units);

    assert_eq!(children(&runs[0], "integration-tests (1/2)", "Integration tests"), ["only-shard-1"]);
    assert!(children(&runs[0], "integration-tests (2/2)", "Integration tests").is_empty());
}

#[test]
fn given_lane_shards_named_without_parentheses_and_units_named_by_their_lane_when_attached_then_each_joins_the_one_shard_that_holds_it() {
    // Given two shards of a lane named `<lane> i/n`, and units written before rows named their shard (only the lane)
    let shard = |n: i64, end: i64| job(&format!("rust-flow {n}/2"), vec![step(5, "rust-flow", 1000, end)]);
    let mut runs = vec![run("1", 100, vec![shard(1, 1600), shard(2, 1300)])];
    let units = [unit("1", "rust-flow", "rust-flow", "both-fit", 1010, 1200), unit("1", "rust-flow", "rust-flow", "only-shard-1", 1350, 1590)];

    // When they are attached
    attach_units(&mut runs, &units);

    // Then the lane matches both shards, so the unit only one could hold sits under it and the other is left out
    assert_eq!(children(&runs[0], "rust-flow 1/2", "rust-flow"), ["only-shard-1"]);
    assert!(children(&runs[0], "rust-flow 2/2", "rust-flow").is_empty());
}

#[test]
fn given_units_that_name_their_shard_when_attached_then_they_join_that_shard_exactly() {
    let shard = |n: i64| job(&format!("integration-tests ({n}/2)"), vec![step(5, "Integration tests", 1000, 1600)]);
    let mut runs = vec![run("1", 100, vec![shard(1), shard(2)])];

    attach_units(&mut runs, &[unit("1", "integration-tests (2/2)", "integration-tests", "crate-a", 1010, 1200)]);

    assert_eq!(children(&runs[0], "integration-tests (2/2)", "Integration tests"), ["crate-a"]);
    assert!(children(&runs[0], "integration-tests (1/2)", "Integration tests").is_empty());
}

#[test]
fn given_running_or_unended_units_when_attached_then_they_give_no_child() {
    let mut runs = vec![run("1", 100, vec![job("cli-e2e-tests", vec![step(1, "CLI e2e tests", 1000, 2000)])])];
    let mut running = unit("1", "cli-e2e-tests", "cli-e2e-tests", "running", 1100, 1200);
    running.outcome = "running".into();
    let unended = CiUnit { ended_ms: None, ..unit("1", "cli-e2e-tests", "cli-e2e-tests", "unended", 1100, 1200) };

    attach_units(&mut runs, &[running, unended]);

    assert!(runs[0].jobs[0].steps[0].children.is_none());
}

#[test]
fn given_two_runs_with_children_when_aggregated_then_the_step_ranks_its_children_by_p50_with_their_own_change() {
    let journeys = |id: &str, ts: i64| run(id, ts, vec![job("ios", vec![step(1, "Run learner journeys", 0, 1000)])]);
    let mut runs = vec![journeys("2", 200), journeys("1", 100)];
    let units = [unit("2", "ios", "ios-e2e-tests", "trace", 10, 310), unit("2", "ios", "ios-e2e-tests", "search", 400, 450), unit("1", "ios", "ios-e2e-tests", "trace", 10, 160), unit("1", "ios", "ios-e2e-tests", "search", 400, 460)];

    attach_units(&mut runs, &units);
    let aggregate = &step_aggregates(&runs)[0];

    let kids = aggregate.children.as_ref().unwrap();
    assert_eq!(kids.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["trace", "search"]);
    assert_eq!((kids[0].n, kids[0].current_p50, kids[0].previous_p50, kids[0].change_pct), (2, Some(300.0), Some(150.0), Some(100.0)));
}

#[test]
fn given_long_steps_with_and_without_children_when_checked_then_only_the_long_ones_without_are_uncovered_longest_first() {
    let mut runs = vec![run("1", 100, vec![job("ios", vec![step(1, "Boot", 0, 400), step(2, "Journeys", 400, 2400), step(3, "Short", 2400, 2410), step(4, "Publish", 2410, 2410 + LONG_STEP_S as i64)])])];
    attach_units(&mut runs, &[unit("1", "ios", "ios-e2e-tests", "case", 500, 900)]);

    let keys = uncovered(&step_aggregates(&runs));

    assert_eq!(keys, ["ios / Boot", "ios / Publish"]);
}
