//! The document of `wf ci db report`, built from a store holding the real ledger's runs, jobs and steps.
use ci_store::application::ports::{CiReport, CiStore};
use ci_store::application::report::{BuildCiReport, BuildCiReportHandler, CiReportDocument, COMMAND_RUNS, NEWEST_RUNS};
use ci_store::domain::records::{CiCommand, CiJob, CiRun, CiStep};
use ci_store::domain::traces::CiUseCase;
use std::collections::BTreeMap;
use std::sync::Arc;
use use_case::UseCase;
use serde_json::Value;

const REAL: &str = include_str!("../ts/src/testing/real/ciRows.json");

fn rows<T: serde::de::DeserializeOwned>(model: &str) -> Vec<T> {
    let all: Value = serde_json::from_str(REAL).unwrap();
    serde_json::from_value(all[model].clone()).unwrap()
}

async fn document(store: &Arc<dyn CiStore>, generated_at: i64) -> CiReportDocument {
    UseCase::bind(BuildCiReportHandler::new(store.clone())).run(BuildCiReport { generated_at, source: "ledger".into() }).await.unwrap()
}

async fn real_store(name: &str) -> Arc<dyn CiStore> {
    let dir = std::env::temp_dir().join(format!("ci-store-report-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let store = ci_store::open(&dir.join("report.sqlite")).await.unwrap();
    let runs = rows::<CiRun>("CiRun");
    let first = runs[0].run_id.clone();
    for run in runs {
        store.write(&CiReport { run: Some(run), ..CiReport::default() }).await.unwrap();
    }
    let steps = rows::<CiStep>("CiStep").into_iter().map(|s| CiStep { run_id: first.clone(), ..s }).collect();
    store.write(&CiReport { jobs: rows::<CiJob>("CiJob"), steps, ..CiReport::default() }).await.unwrap();
    store
}

#[tokio::test]
async fn given_real_runs_jobs_and_steps_when_the_report_is_built_then_runs_are_newest_first_and_every_step_sits_under_its_job_by_number() {
    let store = real_store("order").await;

    let doc = document(&store, 1_796_800_000).await;

    assert_eq!((doc.schema, doc.source.as_str()), (2, "ledger"));
    assert!(!doc.runs.is_empty() && doc.runs.len() <= NEWEST_RUNS);
    assert!(doc.runs.windows(2).all(|w| (w[0].ts, &w[0].run.run_id) >= (w[1].ts, &w[1].run.run_id)));
    let stored = rows::<CiStep>("CiStep").len();
    let listed: usize = doc.runs.iter().flat_map(|r| &r.jobs).map(|j| j.steps.len()).sum();
    assert_eq!(listed, stored, "every stored step is listed, skipped and untimed ones included");
    for job in doc.runs.iter().flat_map(|r| &r.jobs) {
        assert!(job.steps.windows(2).all(|w| w[0].step_no < w[1].step_no));
    }
}

#[tokio::test]
async fn given_commands_for_a_step_when_the_report_is_built_then_the_step_carries_them_in_sequence_order() {
    let store = real_store("commands").await;
    let doc = document(&store, 0).await;
    let (run, job, step) = doc.runs.iter().find_map(|r| r.jobs.iter().find_map(|j| j.steps.first().map(|s| (r.run.run_id.clone(), j.job.clone(), s.step_no)))).unwrap();
    let command = |seq: i64, text: &str| CiCommand { run_id: run.clone(), job: job.clone(), step_no: step, seq, parent_step: "p".into(), command: text.into(), category: "build".into(), subcategory: "s".into(), source: "log".into(), started_ms: None, ended_ms: None, duration_ms: 7, outcome: Some("success".into()) };
    store.write(&CiReport { commands: vec![command(1, "cargo test"), command(0, "cargo build")], ..CiReport::default() }).await.unwrap();

    let doc = document(&store, 0).await;

    let listed = doc.runs.iter().find(|r| r.run.run_id == run).unwrap().jobs.iter().find(|j| j.job == job).unwrap().steps.iter().find(|s| s.step_no == step).unwrap();
    assert_eq!(listed.commands.iter().map(|c| c.command.as_str()).collect::<Vec<_>>(), ["cargo build", "cargo test"]);
    assert_eq!((listed.commands[0].duration_ms, listed.commands[0].category.as_str()), (7, "build"));
}

#[tokio::test]
async fn given_a_run_without_job_rows_when_the_report_is_built_then_it_is_kept_with_a_zero_stamp_and_no_jobs() {
    let store = real_store("bare").await;
    let bare = CiRun { run_id: "1".into(), workflow: None, wall_s: None, runner_s: None, peak_jobs: None, avg_jobs: None, queue_s_total: None, queue_s_max: None, jobs: None, critical_path_job: None, critical_path_s: None, parallel_efficiency: None, };
    store.write(&CiReport { run: Some(bare), ..CiReport::default() }).await.unwrap();

    let doc = document(&store, 0).await;

    let run = doc.runs.iter().find(|r| r.run.run_id == "1").expect("kept");
    assert_eq!((run.ts, run.jobs.len(), run.sha.as_str()), (0, 0, ""));
    assert_eq!(doc.runs.last().map(|r| r.run.run_id.as_str()), Some("1"));
}

#[tokio::test]
async fn given_more_runs_than_keep_commands_when_the_report_is_built_then_the_older_runs_drop_their_commands_and_say_so() {
    let dir = std::env::temp_dir().join(format!("ci-store-report-drop-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let store = ci_store::open(&dir.join("report.sqlite")).await.unwrap();
    let runs = COMMAND_RUNS + 1;
    let bare = |id: String| CiRun { run_id: id, workflow: None, wall_s: None, runner_s: None, peak_jobs: None, avg_jobs: None, queue_s_total: None, queue_s_max: None, jobs: None, critical_path_job: None, critical_path_s: None, parallel_efficiency: None, };
    let mut job = rows::<CiJob>("CiJob").remove(0);
    let mut step = rows::<CiStep>("CiStep").remove(0);
    for i in 1..=runs {
        let id = format!("{i}");
        store.write(&CiReport { run: Some(bare(id.clone())), ..CiReport::default() }).await.unwrap();
        job = CiJob { run_id: id.clone(), ts: 1000 + i as i64, ..job };
        step = CiStep { run_id: id.clone(), job: job.job.clone(), ..step };
        let command = CiCommand { run_id: id, job: job.job.clone(), step_no: step.step_no, seq: 0, parent_step: "p".into(), command: "make".into(), category: "build".into(), subcategory: "s".into(), source: "log".into(), started_ms: None, ended_ms: None, duration_ms: 1, outcome: None };
        store.write(&CiReport { jobs: vec![job.clone()], steps: vec![step.clone()], commands: vec![command], ..CiReport::default() }).await.unwrap();
    }

    let doc = document(&store, 0).await;

    let kept: Vec<(bool, usize)> = doc.runs.iter().map(|r| (r.commands_kept, r.jobs[0].steps[0].commands.len())).collect();
    assert_eq!(kept.len(), runs);
    assert!(kept[..COMMAND_RUNS].iter().all(|k| *k == (true, 1)));
    assert_eq!(kept[COMMAND_RUNS], (false, 0));
    assert_eq!(doc.runs[COMMAND_RUNS].run.run_id, "1", "the oldest run is the one that drops");
}

#[tokio::test]
async fn given_compiler_readings_of_the_newest_run_when_the_report_is_built_then_the_document_carries_them_as_one_point() {
    use ci_store::domain::metrics::CiMetric;
    let store = real_store("compiler").await;
    let newest = document(&store, 1_796_800_000).await.runs[0].run.run_id.clone();
    let reading = |name: &str, value: f64| CiMetric { run_id: newest.clone(), ts: 5, metric: "ci.compiler.output".into(), scope: "tamagui".into(), name: name.into(), value };
    store
        .record_metrics(&[reading("runtime_xstack", 52.0), reading("runtime_ystack", 48.0), reading("hoisted_styles", 619.0), reading("stable_style_views", 208.0), reading("bundle_bytes", 14_090_535.0)])
        .await
        .unwrap();

    let doc = document(&store, 1_796_800_000).await;

    let points = doc.compiler.expect("the run has compiler readings");
    assert_eq!(points.iter().map(|p| (p.run_id.as_str(), p.skin.as_str(), p.hoisted_styles, p.theme_bound_views, p.runtime_stacks)).collect::<Vec<_>>(), vec![(newest.as_str(), "tamagui", 619.0, 208.0, 100.0)]);
}

#[tokio::test]
async fn given_a_job_that_kept_traces_when_the_report_is_built_then_it_carries_the_use_cases_and_a_store_without_any_says_nothing() {
    // Given a store whose jobs kept no traces
    let store = real_store("traces").await;
    assert_eq!(document(&store, 0).await.traces, None);

    // When one job keeps its traces
    let ask = CiUseCase { run_id: "9".into(), job: "browser 1/6".into(), service: "rca-service".into(), use_case: "Ask".into(), ts: 5, calls: 4, failed: 1, cancelled: 0, io: BTreeMap::from([("http".to_string(), 8)]), own_ms: 2.0, total_ms: 40.0 };
    store.record_traces(&[ask], &[]).await.unwrap();

    // Then the report adds them up, with times per call
    let traces = document(&store, 0).await.traces.unwrap();
    let ask = &traces.use_cases[0];
    assert_eq!((traces.runs, ask.use_case.as_str(), ask.io[0].calls, ask.own_ms, ask.total_ms), (1, "Ask", 8, 0.5, 10.0));
}
