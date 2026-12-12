//! The ci-store on rows exported from the real CI ledger. `HealthReport` and `CiMetric` hold no row there, so only the unit tests cover them.
use ci_store::application::ports::CiReport;
use ci_store::domain::jobs::{CiJobResources, CiStepResources};
use ci_store::domain::metrics::CiMetric;
use ci_store::domain::records::*;
use ci_store::domain::rows::{HealthReport, TestResult, WfUsage};
use serde::{de::DeserializeOwned, Serialize};
use serde_json::Value;

const REAL: &str = include_str!("../ts/src/testing/real/ciRows.json");

fn rows<T: DeserializeOwned>(model: &str) -> Vec<T> {
    let all: Value = serde_json::from_str(REAL).unwrap();
    serde_json::from_value(all[model].clone()).unwrap_or_else(|e| panic!("{model}: {e}"))
}

fn assert_round_trip<T: DeserializeOwned + Serialize>(model: &str) {
    let all: Value = serde_json::from_str(REAL).unwrap();
    let read: Vec<T> = rows(model);

    assert!(!read.is_empty(), "{model} has real rows");
    assert_eq!(serde_json::to_value(&read).unwrap(), all[model], "{model}");
}

#[test]
fn given_real_rows_of_every_model_when_read_and_written_back_then_no_field_is_lost() {
    assert_round_trip::<CiRun>("CiRun");
    assert_round_trip::<CiJob>("CiJob");
    assert_round_trip::<CiStep>("CiStep");
    assert_round_trip::<CiTask>("CiTask");
    assert_round_trip::<CiCommand>("CiCommand");
    assert_round_trip::<CiCacheEvent>("CiCacheEvent");
    assert_round_trip::<CiUnit>("CiUnit");
    assert_round_trip::<CiTest>("CiTest");
    assert_round_trip::<CiConcurrency>("CiConcurrency");
    assert_round_trip::<TestResult>("TestResult");
    assert_round_trip::<WfUsage>("WfUsage");
    assert_round_trip::<CiJobResources>("CiJobResources");
    assert_round_trip::<CiStepResources>("CiStepResources");
    assert_round_trip::<CiTaskResources>("CiTaskResources");
    assert_round_trip::<CiMissReason>("CiMissReason");
    assert_round_trip::<CiJobHitRate>("CiJobHitRate");
}

#[test]
fn given_the_real_ledger_holds_no_health_report_or_metric_when_the_export_is_read_then_both_are_empty() {
    assert!(rows::<HealthReport>("HealthReport").is_empty());
    assert!(rows::<CiMetric>("CiMetric").is_empty());
}

#[tokio::test]
async fn given_real_tasks_stored_without_their_derived_columns_when_the_derived_records_are_set_then_the_task_rows_equal_the_real_ones() {
    let dir = std::env::temp_dir().join(format!("ci-store-real-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let store = ci_store::open(&dir.join("real.sqlite")).await.unwrap();
    let real: Vec<CiTask> = rows("CiTask");
    let bare: Vec<CiTask> = real.iter().cloned().map(|t| CiTask { miss_reason: None, miss_detail: None, cores_used: None, concurrent: None, cpu_avg: None, mem_peak_mb: None, ..t }).collect();

    store.write(&CiReport { tasks: bare, ..CiReport::default() }).await.unwrap();
    store.set_task_resources(&rows::<CiTaskResources>("CiTaskResources")).await.unwrap();
    store.set_miss_reasons(&rows::<CiMissReason>("CiMissReason")).await.unwrap();

    let mut read = store.tasks(None, None).await.unwrap();
    let mut expected = real;
    read.sort_by(|a, b| a.hash.cmp(&b.hash));
    expected.sort_by(|a, b| a.hash.cmp(&b.hash));
    assert_eq!(read, expected);
}

#[tokio::test]
async fn given_real_jobs_and_steps_stored_when_read_back_by_run_then_they_equal_the_real_rows() {
    let dir = std::env::temp_dir().join(format!("ci-store-real-jobs-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let store = ci_store::open(&dir.join("real.sqlite")).await.unwrap();
    let jobs: Vec<CiJob> = rows("CiJob");
    let steps: Vec<CiStep> = rows("CiStep");

    store.write(&CiReport { jobs: jobs.clone(), steps: steps.clone(), ..CiReport::default() }).await.unwrap();

    for job in &jobs {
        let read = store.report(&job.run_id).await.unwrap();
        assert!(read.jobs.contains(job), "job {} of run {}", job.job, job.run_id);
    }
    for step in &steps {
        let read = store.report(&step.run_id).await.unwrap();
        assert!(read.steps.contains(step), "step {} of run {}", step.step_no, step.run_id);
    }
}
