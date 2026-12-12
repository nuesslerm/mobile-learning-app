//! The per-step aggregate of the report window: nearest-rank percentiles, the newest half against the older half, and what gives no sample.
use ci_store::domain::records::CiRun;
use ci_store::domain::report::{percentile, period, step_aggregates, CiReportJob, CiReportRun, CiReportStep, TREND_POINTS};

fn step(no: i64, name: &str, secs: Option<f64>, conclusion: &str) -> CiReportStep {
    CiReportStep { step_no: no, name: name.into(), started: None, completed: None, duration_s: secs, conclusion: Some(conclusion.into()), idle_s: None, saturated_s: None, commands: vec![], children: None }
}

fn job(name: &str, ts: i64, conclusion: &str, steps: Vec<CiReportStep>) -> CiReportJob {
    CiReportJob { job: name.into(), secs: 0, conclusion: Some(conclusion.into()), ts, steps }
}

fn run(id: &str, ts: i64, jobs: Vec<CiReportJob>) -> CiReportRun {
    let bare = CiRun { run_id: id.into(), workflow: None, wall_s: None, runner_s: None, peak_jobs: None, avg_jobs: None, queue_s_total: None, queue_s_max: None, jobs: None, critical_path_job: None, critical_path_s: None, parallel_efficiency: None, baseline_run_id: None, suggestion: None };
    CiReportRun { run: bare, sha: String::new(), ts, jobs, commands_kept: true }
}

/// Runs newest first, the build job's Compile step taking `secs[i]` in run `i`.
fn compile_runs(secs: &[f64]) -> Vec<CiReportRun> {
    let n = secs.len() as i64;
    secs.iter().enumerate().map(|(i, s)| run(&format!("r{}", n - i as i64), 1000 + n - i as i64, vec![job("build", 1000 + n - i as i64, "success", vec![step(1, "Compile", Some(*s), "success")])])).collect()
}

#[test]
fn given_twenty_sorted_values_when_percentiles_are_taken_then_they_are_nearest_rank() {
    let values: Vec<f64> = (1..=20).map(f64::from).collect();

    let (p50, p95, p100) = (percentile(&values, 0.5), percentile(&values, 0.95), percentile(&values, 1.0));

    assert_eq!((p50, p95, p100), (Some(10.0), Some(19.0), Some(20.0)));
    assert_eq!(percentile(&[], 0.5), None);
    assert_eq!(percentile(&[7.0], 0.95), Some(7.0));
}

#[test]
fn given_a_step_over_ten_runs_when_aggregated_then_p50_and_p95_cover_every_run_and_the_newest_half_is_the_current_period() {
    // Newest first: the newest five took 20 s, the older five 10 s.
    let runs = compile_runs(&[20.0, 21.0, 20.0, 22.0, 20.0, 10.0, 11.0, 10.0, 12.0, 10.0]);

    let aggregates = step_aggregates(&runs);

    let a = &aggregates[0];
    assert_eq!((a.key.as_str(), a.job.as_str(), a.step.as_str(), a.n), ("build / Compile", "build", "Compile", 10));
    assert_eq!((a.p50, a.p95), (12.0, 22.0));
    assert_eq!((a.current_p50, a.previous_p50), (Some(20.0), Some(10.0)));
    assert_eq!(a.change_pct, Some(100.0));
    assert_eq!(period(&runs).current_runs, 5);
}

#[test]
fn given_an_odd_number_of_runs_when_the_period_is_split_then_the_current_period_takes_the_larger_half_and_starts_at_its_oldest_run() {
    let runs = compile_runs(&[1.0, 2.0, 3.0, 4.0, 5.0]);

    let p = period(&runs);

    assert_eq!((p.current_runs, p.previous_runs, p.current_from), (3, 2, runs[2].ts));
}

#[test]
fn given_a_run_without_a_stamp_when_aggregated_then_it_gives_no_sample_and_does_not_count_in_the_period() {
    let mut runs = compile_runs(&[5.0, 5.0]);
    runs.push(run("bare", 0, vec![job("build", 0, "success", vec![step(1, "Compile", Some(500.0), "success")])]));

    let (aggregates, p) = (step_aggregates(&runs), period(&runs));

    assert_eq!((aggregates[0].n, aggregates[0].p95), (2, 5.0));
    assert_eq!((p.current_runs, p.previous_runs), (1, 1));
}

#[test]
fn given_skipped_steps_skipped_jobs_placeholder_jobs_and_untimed_steps_when_aggregated_then_none_of_them_gives_a_sample() {
    let runs = vec![run(
        "1",
        100,
        vec![
            job("build", 100, "success", vec![step(1, "Compile", Some(30.0), "success"), step(2, "Deploy", Some(0.0), "skipped"), step(3, "Upload", None, "success")]),
            job("deploy", 100, "skipped", vec![step(1, "Ship", Some(9.0), "success")]),
            job("sampler", 0, "success", vec![step(1, "Sample", Some(9.0), "success")]),
        ],
    )];

    let keys: Vec<String> = step_aggregates(&runs).into_iter().map(|a| a.key).collect();

    assert_eq!(keys, ["build / Compile"]);
}

#[test]
fn given_a_step_name_twice_in_one_job_when_aggregated_then_the_run_gives_one_sample_of_their_sum() {
    let runs = vec![run("1", 100, vec![job("e2e", 100, "success", vec![step(3, "Run sccache", Some(4.0), "success"), step(9, "Run sccache", Some(6.0), "success")])])];

    let a = &step_aggregates(&runs)[0];

    assert_eq!((a.n, a.p50), (1, 10.0));
}

#[test]
fn given_a_step_in_one_period_only_when_aggregated_then_the_change_is_null() {
    let mut runs = compile_runs(&[3.0, 3.0, 3.0, 3.0]);
    runs[0].jobs[0].steps.push(step(2, "New check", Some(8.0), "success"));

    let new_check = step_aggregates(&runs).into_iter().find(|a| a.step == "New check").unwrap();

    assert_eq!((new_check.current_p50, new_check.previous_p50, new_check.change_pct), (Some(8.0), None, None));
}

#[test]
fn given_a_previous_median_of_zero_when_aggregated_then_the_change_is_null_not_infinite() {
    let runs = compile_runs(&[4.0, 0.0]);

    let a = &step_aggregates(&runs)[0];

    assert_eq!((a.current_p50, a.previous_p50, a.change_pct), (Some(4.0), Some(0.0), None));
}

#[test]
fn given_more_runs_than_trend_points_when_aggregated_then_the_trend_keeps_the_newest_oldest_first() {
    let secs: Vec<f64> = (0..TREND_POINTS + 5).map(|i| i as f64).collect();
    let runs = compile_runs(&secs);

    let trend = &step_aggregates(&runs)[0].trend;

    assert_eq!(trend.len(), TREND_POINTS);
    assert_eq!(trend.last().map(|p| (p.run_id.as_str(), p.secs)), Some((runs[0].run.run_id.as_str(), 0.0)));
    assert_eq!(trend.first().map(|p| p.secs), Some((TREND_POINTS - 1) as f64));
}

#[test]
fn given_several_steps_when_aggregated_then_they_are_sorted_by_p95_longest_first() {
    let runs = vec![run("1", 100, vec![job("build", 100, "success", vec![step(1, "Short", Some(1.0), "success"), step(2, "Long", Some(90.0), "success"), step(3, "Mid", Some(30.0), "success")])])];

    let order: Vec<String> = step_aggregates(&runs).into_iter().map(|a| a.step).collect();

    assert_eq!(order, ["Long", "Mid", "Short"]);
}
