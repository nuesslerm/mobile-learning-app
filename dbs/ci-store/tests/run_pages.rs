//! The dashboard's run pages, read from a store holding the rows a hosted run keeps.
use ci_store::application::ports::{CiReport, CiStore, CommitTitles};
use ci_store::application::run_pages::{BuildRunPages, BuildRunPagesHandler, CiPhase, CiRunCache, CiRunIndex, CiRunLevels, CiRunPage};
use ci_store::domain::metrics::CiMetric;
use ci_store::domain::plan::{CiPlan, CiPlanRows, CiPlanTarget};
use ci_store::domain::records::{CiJob, CiRun, CiSample, CiStep, CiTask};
use std::sync::Arc;
use use_case::UseCase;
use serde_json::{json, Value};

const LEVELS: CiRunLevels = CiRunLevels { idle_cpu_pct: 25.0, saturated_cpu_pct: 90.0, saturated_psi_pct: 20.0, sample_s: 5 };
const START: i64 = 1_798_000_000;

/// A row of the store from the fields that matter here, the others empty.
fn row<T: serde::de::DeserializeOwned>(empty: Value, given: Value) -> T {
    let mut row = empty;
    row.as_object_mut().unwrap().extend(given.as_object().unwrap().clone());
    serde_json::from_value(row).unwrap()
}

fn job(run: &str, name: &str, ready: i64, queued: i64, secs: i64, conclusion: &str) -> CiJob {
    row(
        json!({"area": "", "ts": START, "kind": "", "queued": 0, "group_key": null, "step": null, "excerpt": null, "runner": null, "workflow": null, "cores": 4, "samples": null, "cpu_avg": null, "cpu_p95": null, "cpu_max": null, "iowait_avg": null,
            "mem_avg_mb": null, "mem_peak_mb": null, "mem_total_mb": null, "swap_peak_mb": null, "load1_max": null, "psi_cpu_max": null, "psi_mem_max": null, "psi_io_max": null, "read_mb": null, "write_mb": null, "duration_s": null, "idle_s": null, "saturated_s": null}),
        json!({"run_id": run, "job": name, "sha": format!("sha-{run}"), "secs": secs, "conclusion": conclusion, "started": START + ready + queued, "queued_s": queued}),
    )
}

fn step(run: &str, job: &str, no: i64, name: &str, from: i64, to: i64) -> CiStep {
    CiStep {
        run_id: run.into(),
        job: job.into(),
        step_no: no,
        step: Some(name.into()),
        started: Some(START + from),
        completed: Some(START + to),
        duration_s: Some((to - from) as f64),
        conclusion: Some("success".into()),
        idle_s: None,
        saturated_s: None,
        iowait_avg: None,
    }
}

fn task(run: &str, job: &str, name: &str, from: i64, to: i64, outcome: &str, passed: i64) -> CiTask {
    row(
        json!({"area": "", "sha": "s", "ts": START, "job": "flow", "cpu_s": null, "workflow": null, "gh_job": null, "attempt": null, "cores_used": null, "concurrent": null, "cpu_avg": null, "mem_peak_mb": null}),
        json!({"run_id": run, "task": name, "hash": format!("hash of {name}"), "outcome": outcome, "ms": (to - from) * 1000, "passed": passed, "started_ms": (START + from) * 1000, "ended_ms": (START + to) * 1000, "shard": job}),
    )
}

fn planned(run: &str, target: &str, job: Option<&str>, decision: &str) -> CiPlanTarget {
    CiPlanTarget {
        run_id: run.into(),
        target: target.into(),
        hash: format!("hash of {target}"),
        suite: "flow".into(),
        job: job.map(String::from),
        decision: decision.into(),
        why: "a file it reads changed".into(),
        changed: vec!["a.rs".into()],
        changed_count: 3,
        seconds: Some(40),
        measured: true,
        fresh: false,
    }
}

fn run_of(run: &str, chain: &str) -> CiRun {
    CiRun {
        run_id: run.into(),
        workflow: Some("ci".into()),
        wall_s: Some(300.0),
        runner_s: None,
        peak_jobs: None,
        avg_jobs: None,
        queue_s_total: None,
        queue_s_max: None,
        jobs: None,
        critical_path_job: Some(chain.into()),
        critical_path_s: None,
        parallel_efficiency: None,
    }
}

/// A run in which `browser 1/1` starts after setup, prepares, waits for the web export, tests and uploads.
async fn planned_run(store: &dyn CiStore, run: &str) {
    let browser = "browser 1/1";
    store
        .write(&CiReport {
            run: Some(run_of(run, "setup > browser 1/1")),
            jobs: vec![job(run, "setup", 0, 2, 98, "success"), job(run, browser, 100, 5, 195, "failure"), job(run, "android", 100, 0, 0, "skipped")],
            steps: vec![
                step(run, "setup", 1, "Run ./.github/actions/setup-job", 2, 60),
                step(run, "setup", 2, "This commit's wf", 60, 100),
                step(run, browser, 1, "Set up job", 105, 150),
                step(run, browser, 2, "Run ./.github/actions/await-artifact", 150, 170),
                step(run, browser, 3, "The web export of this run", 170, 175),
                step(run, browser, 4, "Run the e2e tests", 175, 290),
                step(run, browser, 5, "Upload the run bundles", 290, 300),
            ],
            tasks: vec![
                task(run, browser, "e2e-b:e2e-browser", 230, 290, "ran", 0),
                task(run, browser, "e2e-a:e2e-browser", 175, 230, "ran", 1),
                task(run, browser, "e2e-c:e2e-browser", 230, 231, "hit", 1),
            ],
            ..CiReport::default()
        })
        .await
        .unwrap();
    let sample = |t: i64, cpu: f64| CiSample {
        run_id: run.into(),
        job: browser.into(),
        t: START + t,
        cpu,
        mem_used_mb: 2000.0,
        mem_total_mb: None,
        iowait_pct: None,
        load1: None,
        swap_used_mb: None,
        psi_cpu: Some(1.0),
        psi_mem: None,
        psi_io: None,
        procs_running: None,
        read_kb: None,
        write_kb: None,
    };
    store.record_samples(&[sample(110, 5.0), sample(200, 95.0)]).await.unwrap();
    let request = |ts: i64, scope: &str, name: &str, value: f64| CiMetric { run_id: run.into(), ts, metric: "ci.cache.requests".into(), scope: scope.into(), name: name.into(), value };
    store.record_metrics(&[request(1, "targets", "hit", 3.0), request(2, "targets", "hit", 1.0), request(1, "targets", "miss", 2.0), request(1, "targets", "skipped", 1.0)]).await.unwrap();
    let plan = CiPlan { run_id: run.into(), sha: "s".into(), ts: START, work_s: 210, at_once: 40, unmeasured_s: 30, cache_off: None };
    let targets = vec![
        planned(run, "e2e-a:e2e-browser", Some(browser), "run"),
        planned(run, "e2e-d:e2e-browser", Some(browser), "run"),
        planned(run, "x:lint", None, "saved"),
        planned(run, "y:lint", None, "saved"),
        planned(run, "ios:e2e", None, "elsewhere"),
    ];
    store.record_plan(&CiPlanRows { plan, jobs: vec![], targets }).await.unwrap();
}

struct Titled;

impl CommitTitles for Titled {
    fn title_of(&self, sha: &str) -> String {
        format!("commit {sha}")
    }
}

async fn pages(store: &Arc<dyn CiStore>, want: usize) -> (CiRunIndex, Vec<CiRunPage>) {
    UseCase::bind(BuildRunPagesHandler::new(store.clone(), Arc::new(Titled))).run(BuildRunPages { want, levels: LEVELS, generated_at: 9 }).await.unwrap()
}

async fn empty_store() -> (tempfile::TempDir, Arc<dyn CiStore>) {
    let dir = tempfile::tempdir().unwrap();
    let store = ci_store::open(&dir.path().join("ci.sqlite")).await.unwrap();
    (dir, store)
}

#[tokio::test]
async fn given_a_job_that_waited_for_a_build_when_its_page_is_read_then_its_time_is_split_into_waiting_queue_setup_tests_and_upload() {
    // Given a planned run whose browser job waited for setup, for a machine and for the web export
    let (_dir, store) = empty_store().await;
    planned_run(&*store, "7").await;

    // When its page is read
    let (_, read) = pages(&store, 5).await;

    // Then the job's time is told apart from the moment the run started, without a gap
    let browser = read[0].jobs.iter().find(|j| j.job == "browser 1/1").unwrap();
    let spans: Vec<(CiPhase, f64, f64)> = browser.steps.iter().map(|s| (s.phase, s.from_s, s.to_s)).collect();
    use CiPhase::{Build, Queue, Setup, Tests, Upload, Waiting};
    assert_eq!(spans, [(Waiting, 0.0, 100.0), (Queue, 100.0, 105.0), (Setup, 105.0, 150.0), (Waiting, 150.0, 170.0), (Setup, 170.0, 175.0), (Tests, 175.0, 290.0), (Upload, 290.0, 300.0)]);
    let setup = read[0].jobs.iter().find(|j| j.job == "setup").unwrap();
    assert_eq!(setup.steps.iter().map(|s| s.phase).collect::<Vec<_>>(), [Queue, Setup, Build]);
    // And the skipped job is not drawn, the jobs that decided the finish are named, and the readings are on the same clock
    assert_eq!((read[0].jobs.len(), read[0].chain.clone()), (2, vec!["setup".to_string(), browser.job.clone()]));
    assert_eq!(browser.readings.as_ref().unwrap().at_s, [110.0, 200.0]);
}

#[tokio::test]
async fn given_a_planned_run_when_its_page_is_read_then_each_target_has_its_reason_and_one_that_left_no_row_is_missing() {
    // Given a plan of two targets of which one never ran, and two more the plan does not hold
    let (_dir, store) = empty_store().await;
    planned_run(&*store, "7").await;

    // When its page is read
    let (_, read) = pages(&store, 5).await;

    // Then the targets are in the order they ran, each with its outcome, and only the planned ones say why
    let targets = &read[0].jobs.iter().find(|j| j.job == "browser 1/1").unwrap().targets;
    let seen: Vec<(&str, &str, bool)> = targets.iter().map(|t| (t.target.as_str(), t.outcome.as_str(), t.reason.is_some())).collect();
    assert_eq!(seen, [("e2e-a:e2e-browser", "ran", true), ("e2e-b:e2e-browser", "failed", false), ("e2e-c:e2e-browser", "replayed", false), ("e2e-d:e2e-browser", "missing", true)]);
    assert_eq!((targets[0].reason.as_ref().unwrap().changed_count, targets[3].from_s), (3, None));
    // And the head counts them with what the plan saved, and names the job that failed
    let head = &read[0].run;
    assert_eq!((head.targets.ran, head.targets.replayed, head.targets.failed, head.targets.saved, head.targets.elsewhere), (1, 1, 1, Some(2), Some(1)));
    assert_eq!((head.conclusion.as_str(), head.failed_jobs.as_slice(), head.wall_s, head.title.as_str()), ("failure", ["browser 1/1".to_string()].as_slice(), 300.0, "commit sha-7"));
    // And the cache's answers are summed over the jobs
    assert_eq!(read[0].caches, [CiRunCache { cache: "targets".into(), hits: 4, misses: 2, writes: 0, refused: 1 }]);
}

#[tokio::test]
async fn given_a_run_from_before_plans_and_readings_were_kept_when_its_page_is_read_then_they_are_missing_rather_than_empty() {
    // Given a run with one finished job and nothing else, before a planned one
    let (_dir, store) = empty_store().await;
    let mut old = job("6", "setup", -900, 0, 60, "success");
    old.queued_s = None;
    store.write(&CiReport { jobs: vec![old], ..CiReport::default() }).await.unwrap();
    planned_run(&*store, "7").await;

    // When both are read, and when only one is asked for
    let (index, read) = pages(&store, 5).await;
    let (newest, _) = pages(&store, 1).await;

    // Then the newer run comes first and is compared with the older, which has no plan, no saved count and no readings
    assert_eq!(index.runs.iter().map(|r| r.run_id.as_str()).collect::<Vec<_>>(), ["7", "6"]);
    assert_eq!(read[0].previous.as_ref().map(|r| r.run_id.as_str()), Some("6"));
    assert_eq!((read[1].plan.as_ref(), read[1].run.targets.saved, read[1].jobs[0].readings.as_ref(), read[1].previous.as_ref()), (None, None, None, None));
    assert_eq!(newest.runs.len(), 1);
}

#[tokio::test]
async fn given_a_job_cancelled_before_a_machine_took_it_when_its_page_is_read_then_its_wait_is_not_machine_time() {
    // Given a run whose tests were cancelled while they waited for setup, which GitHub still gives a start and an end
    let (_dir, store) = empty_store().await;
    let jobs = vec![job("8", "setup", 0, 2, 98, "cancelled"), job("8", "tests 1/2", 100, 0, 50, "cancelled")];
    store.write(&CiReport { jobs, steps: vec![step("8", "setup", 1, "Set up job", 2, 100)], ..CiReport::default() }).await.unwrap();

    // When its page is read
    let (_, read) = pages(&store, 1).await;

    // Then only the job that had a machine counts as machine time
    assert_eq!((read[0].run.jobs, read[0].run.runner_s), (2, 98.0));
}

#[tokio::test]
async fn given_a_failed_job_when_its_page_is_read_then_it_has_the_failed_step_and_what_its_log_said_and_a_passed_one_has_neither() {
    // Given a run with a job that passed and one whose log was read when it failed
    let (_dir, store) = empty_store().await;
    let mut red = job("8", "tests 1/2", 0, 2, 98, "failure");
    (red.step, red.excerpt) = (Some("Run the targets of this job".into()), Some("error: a is missing".into()));
    store.write(&CiReport { jobs: vec![red, job("8", "tests 2/2", 0, 2, 50, "success")], ..CiReport::default() }).await.unwrap();

    // When its page is read
    let (_, read) = pages(&store, 1).await;

    // Then only the failed job says why
    let said: Vec<_> = read[0].jobs.iter().map(|j| (j.job.as_str(), j.failure.as_ref().map(|f| (f.step.as_str(), f.excerpt.as_str())))).collect();
    assert_eq!(said, [("tests 1/2", Some(("Run the targets of this job", "error: a is missing"))), ("tests 2/2", None)]);
}
