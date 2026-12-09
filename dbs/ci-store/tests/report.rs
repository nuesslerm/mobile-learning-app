//! The document of `wf ci db report`, built from a store holding the real ledger's runs, jobs and steps.
use ci_store::application::ports::CiReport;
use ci_store::application::report::{document, NEWEST_RUNS};
use ci_store::domain::records::{CiJob, CiRun, CiStep};
use serde_json::Value;

const REAL: &str = include_str!("../ts/src/testing/real/ciRows.json");

fn rows<T: serde::de::DeserializeOwned>(model: &str) -> Vec<T> {
    let all: Value = serde_json::from_str(REAL).unwrap();
    serde_json::from_value(all[model].clone()).unwrap()
}

async fn real_store(name: &str) -> Box<dyn ci_store::application::store::CiStore> {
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
async fn given_real_runs_jobs_and_steps_when_the_report_is_built_then_runs_are_newest_first_and_steps_longest_first() {
    let store = real_store("order").await;

    let doc = document(&*store, 1_796_800_000, "ledger").await.unwrap();

    assert_eq!((doc.schema, doc.source.as_str()), (1, "ledger"));
    assert!(!doc.runs.is_empty() && doc.runs.len() <= NEWEST_RUNS);
    assert!(doc.runs.windows(2).all(|w| (w[0].ts, &w[0].run.run_id) >= (w[1].ts, &w[1].run.run_id)));
    for run in &doc.runs {
        assert!(run.steps.windows(2).all(|w| w[0].secs >= w[1].secs));
        assert!(run.steps.iter().all(|s| s.secs > 0.0));
    }
    assert!(doc.runs.iter().any(|r| !r.steps.is_empty()), "a real run carries timed steps");
}

#[tokio::test]
async fn given_a_run_without_job_rows_when_the_report_is_built_then_it_is_kept_with_a_zero_stamp_and_no_jobs() {
    let store = real_store("bare").await;
    let bare = CiRun { run_id: "1".into(), workflow: None, wall_s: None, runner_s: None, peak_jobs: None, avg_jobs: None, queue_s_total: None, queue_s_max: None, jobs: None, critical_path_job: None, critical_path_s: None, parallel_efficiency: None, baseline_run_id: None, suggestion: None };
    store.write(&CiReport { run: Some(bare), ..CiReport::default() }).await.unwrap();

    let doc = document(&*store, 0, "ledger").await.unwrap();

    let run = doc.runs.iter().find(|r| r.run.run_id == "1").expect("kept");
    assert_eq!((run.ts, run.jobs.len(), run.steps.len(), run.sha.as_str()), (0, 0, 0, ""));
    assert_eq!(doc.runs.last().map(|r| r.run.run_id.as_str()), Some("1"));
}
