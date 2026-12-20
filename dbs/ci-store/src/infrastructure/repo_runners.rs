use sea_orm::{ColumnTrait, DbErr, EntityTrait, QueryFilter, QueryOrder};

use super::entities::{ci_job, ci_task, ci_unit};
use super::repo::SqliteCiStore;
use crate::application::ports::StoreError;
use crate::application::ports_jobs::CiJobReader;
use crate::application::ports_runners::{RunnerReport, RunnerRows};
use crate::application::ports_samples::SamplesReader;

fn backend(e: DbErr) -> StoreError {
    StoreError::Backend(e.to_string())
}

#[async_trait::async_trait]
impl RunnerReport for SqliteCiStore {
    async fn runner_rows(&self, run_id: &str) -> Result<RunnerRows, StoreError> {
        let db = &self.db;
        let jobs = ci_job::Entity::find().filter(ci_job::Column::RunId.eq(run_id)).order_by_asc(ci_job::Column::Job).order_by_asc(ci_job::Column::Area).all(db).await.map_err(backend)?;
        let units = ci_unit::Entity::find()
            .filter(ci_unit::Column::RunId.eq(run_id))
            .order_by_asc(ci_unit::Column::Job)
            .order_by_asc(ci_unit::Column::StartedMs)
            .order_by_asc(ci_unit::Column::Stage)
            .order_by_asc(ci_unit::Column::Unit)
            .all(db)
            .await
            .map_err(backend)?;
        let tasks = ci_task::Entity::find()
            .filter(ci_task::Column::RunId.eq(run_id))
            .order_by_asc(ci_task::Column::StartedMs)
            .order_by_asc(ci_task::Column::Task)
            .order_by_asc(ci_task::Column::Area)
            .order_by_asc(ci_task::Column::Hash)
            .all(db)
            .await
            .map_err(backend)?;
        Ok(RunnerRows {
            jobs: jobs.into_iter().map(Into::into).collect(),
            steps: self.steps(run_id).await?,
            units: units.into_iter().map(Into::into).collect(),
            tasks: tasks.into_iter().map(Into::into).collect(),
            samples: self.samples_of_run(run_id).await?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::ports::{CiReport, CiWriter};
    use crate::application::ports_samples::SamplesWriter;
    use crate::domain::records::{CiJob, CiSample, CiStep, CiTask, CiUnit};

    fn job(run: &str, name: &str) -> CiJob {
        CiJob {
            run_id: run.into(), area: String::new(), job: name.into(), sha: "abc".into(), ts: 100, kind: "rust-flow".into(), secs: 461, queued: 2, conclusion: Some("success".into()), started: Some(90), group_key: None, step: None,
            excerpt: None, queued_s: Some(2), runner: Some("GitHub Actions 1000127781".into()), workflow: Some("ci".into()), cores: Some(4), samples: Some(92), cpu_avg: Some(71.0), cpu_p95: Some(98.0), cpu_max: Some(100.0),
            iowait_avg: Some(2.0), mem_avg_mb: Some(6000.0), mem_peak_mb: Some(9000.0), mem_total_mb: Some(16_000.0), swap_peak_mb: Some(0.0), load1_max: Some(6.5), psi_cpu_max: Some(30.0), psi_mem_max: None, psi_io_max: None,
            read_mb: Some(120.0), write_mb: Some(800.0), duration_s: Some(461.0), idle_s: Some(40.0), saturated_s: Some(200.0),
        }
    }

    fn step(run: &str, job: &str, no: i64) -> CiStep {
        CiStep { run_id: run.into(), job: job.into(), step_no: no, step: Some(format!("step {no}")), started: Some(90 + no), completed: Some(91 + no), duration_s: Some(1.0), conclusion: Some("success".into()), idle_s: Some(0.0), saturated_s: Some(0.0), iowait_avg: None }
    }

    fn unit(run: &str, job: &str, started_ms: i64) -> CiUnit {
        CiUnit { run_id: run.into(), job: job.into(), stage: "rust-flow".into(), unit: format!("crate-pipeline/u{started_ms}"), started_ms, ended_ms: Some(started_ms + 10), ms: Some(10), outcome: "ran".into() }
    }

    fn task(run: &str, name: &str, started_ms: i64, shard: &str) -> CiTask {
        CiTask {
            run_id: run.into(), area: String::new(), task: name.into(), hash: "h".into(), sha: "abc".into(), ts: 100_000, job: "rust-flow".into(), outcome: "ran".into(), ms: 5, passed: 1, started_ms: Some(started_ms),
            ended_ms: Some(started_ms + 5), cpu_s: Some(3.5), workflow: None, gh_job: None, cache_stage: None, attempt: None, restored_key: None, dir_has_hash: None, db_has_hash: None, miss_reason: None, miss_detail: None,
            cores_used: None, concurrent: None, cpu_avg: None, mem_peak_mb: None, shard: Some(shard.into()),
        }
    }

    fn sample(run: &str, job: &str, t: i64) -> CiSample {
        CiSample { run_id: run.into(), job: job.into(), t, cpu: 93.0, mem_used_mb: 4000.0, mem_total_mb: Some(16_000.0), iowait_pct: Some(0.5), load1: Some(4.0), swap_used_mb: Some(0.0), psi_cpu: Some(25.0), psi_mem: None, psi_io: None, procs_running: Some(4), read_kb: Some(10), write_kb: Some(20) }
    }

    async fn store_with_run(store: &SqliteCiStore, run: &str) {
        let (a, b) = ("rust-flow 2/29", "rust-flow 1/29");
        let report = CiReport {
            jobs: vec![job(run, a), job(run, b)],
            steps: vec![step(run, a, 2), step(run, a, 1)],
            units: vec![unit(run, a, 500), unit(run, a, 100)],
            tasks: vec![task(run, "crate-pipeline:b", 300, a), task(run, "crate-pipeline:a", 200, b)],
            ..CiReport::default()
        };
        store.write(&report).await.unwrap();
        store.record_samples(&[sample(run, a, 20), sample(run, a, 10), sample(run, b, 15)]).await.unwrap();
    }

    #[tokio::test]
    async fn given_two_stored_runs_when_the_runner_rows_of_one_are_read_then_only_its_rows_return_in_export_order() {
        let store = SqliteCiStore::connect("sqlite::memory:").await.unwrap();
        store_with_run(&store, "1").await;
        store_with_run(&store, "2").await;

        let rows = store.runner_rows("2").await.unwrap();

        let (a, b) = ("rust-flow 2/29", "rust-flow 1/29");
        assert_eq!(rows.jobs, [job("2", b), job("2", a)]);
        assert_eq!(rows.steps, [step("2", a, 1), step("2", a, 2)]);
        assert_eq!(rows.units, [unit("2", a, 100), unit("2", a, 500)]);
        assert_eq!(rows.tasks, [task("2", "crate-pipeline:a", 200, b), task("2", "crate-pipeline:b", 300, a)]);
        assert_eq!(rows.samples, [sample("2", b, 15), sample("2", a, 10), sample("2", a, 20)]);
    }

    #[tokio::test]
    async fn given_a_run_that_is_not_stored_when_its_runner_rows_are_read_then_they_are_empty() {
        let store = SqliteCiStore::connect("sqlite::memory:").await.unwrap();
        store_with_run(&store, "1").await;

        assert_eq!(store.runner_rows("404").await.unwrap(), RunnerRows::default());
    }
}
