use sea_orm::ActiveValue::Set;
use sea_orm::{ColumnTrait, DbErr, EntityTrait, QueryFilter, QueryOrder, TransactionTrait};

use super::entities::ci_sample;
use super::repo::SqliteCiStore;
use crate::application::ports::StoreError;
use crate::application::ports::samples::{SamplesReader, SamplesWriter};
use crate::domain::records::CiSample;

fn backend(e: DbErr) -> StoreError {
    StoreError::Backend(e.to_string())
}

/// SQLite caps bound variables per statement, so readings go in chunks.
const CHUNK: usize = 500;

impl From<CiSample> for ci_sample::ActiveModel {
    fn from(r: CiSample) -> Self {
        Self {
            run_id: Set(r.run_id),
            job: Set(r.job),
            t: Set(r.t),
            cpu: Set(r.cpu),
            mem_used_mb: Set(r.mem_used_mb),
            mem_total_mb: Set(r.mem_total_mb),
            iowait_pct: Set(r.iowait_pct),
            load1: Set(r.load1),
            swap_used_mb: Set(r.swap_used_mb),
            psi_cpu: Set(r.psi_cpu),
            psi_mem: Set(r.psi_mem),
            psi_io: Set(r.psi_io),
            procs_running: Set(r.procs_running),
            read_kb: Set(r.read_kb),
            write_kb: Set(r.write_kb),
        }
    }
}

impl From<ci_sample::Model> for CiSample {
    fn from(m: ci_sample::Model) -> Self {
        Self {
            run_id: m.run_id,
            job: m.job,
            t: m.t,
            cpu: m.cpu,
            mem_used_mb: m.mem_used_mb,
            mem_total_mb: m.mem_total_mb,
            iowait_pct: m.iowait_pct,
            load1: m.load1,
            swap_used_mb: m.swap_used_mb,
            psi_cpu: m.psi_cpu,
            psi_mem: m.psi_mem,
            psi_io: m.psi_io,
            procs_running: m.procs_running,
            read_kb: m.read_kb,
            write_kb: m.write_kb,
        }
    }
}

#[async_trait::async_trait]
impl SamplesWriter for SqliteCiStore {
    async fn record_samples(&self, rows: &[CiSample]) -> Result<(), StoreError> {
        let tx = self.db.begin().await.map_err(backend)?;
        for chunk in rows.chunks(CHUNK) {
            ci_sample::Entity::insert_many(chunk.iter().cloned().map(ci_sample::ActiveModel::from)).on_conflict_do_nothing().exec(&tx).await.map_err(backend)?;
        }
        tx.commit().await.map_err(backend)
    }
}

#[async_trait::async_trait]
impl SamplesReader for SqliteCiStore {
    async fn samples_of_run(&self, run_id: &str) -> Result<Vec<CiSample>, StoreError> {
        let rows = ci_sample::Entity::find().filter(ci_sample::Column::RunId.eq(run_id)).order_by_asc(ci_sample::Column::Job).order_by_asc(ci_sample::Column::T).all(&self.db).await.map_err(backend)?;
        Ok(rows.into_iter().map(Into::into).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reading(run: &str, job: &str, t: i64, cpu: f64) -> CiSample {
        CiSample {
            run_id: run.into(),
            job: job.into(),
            t,
            cpu,
            mem_used_mb: 2048.5,
            mem_total_mb: Some(16_000.0),
            iowait_pct: Some(1.5),
            load1: Some(3.2),
            swap_used_mb: None,
            psi_cpu: Some(12.0),
            psi_mem: Some(0.0),
            psi_io: None,
            procs_running: Some(5),
            read_kb: Some(1024),
            write_kb: None,
        }
    }

    #[tokio::test]
    async fn given_readings_of_two_runs_when_one_run_is_read_then_its_readings_return_whole_by_job_and_time() {
        let store = SqliteCiStore::connect("sqlite::memory:").await.unwrap();
        store.record_samples(&[reading("1", "rust-flow 2/29", 20, 95.0), reading("1", "rust-flow 1/29", 30, 10.0), reading("1", "rust-flow 2/29", 15, 40.0), reading("2", "rust-flow 1/29", 5, 1.0)]).await.unwrap();

        let rows = store.samples_of_run("1").await.unwrap();

        assert_eq!(rows, [reading("1", "rust-flow 1/29", 30, 10.0), reading("1", "rust-flow 2/29", 15, 40.0), reading("1", "rust-flow 2/29", 20, 95.0)]);
    }

    #[tokio::test]
    async fn given_a_stored_reading_when_the_same_run_job_and_second_is_recorded_again_then_the_first_values_stay_and_no_row_is_added() {
        let store = SqliteCiStore::connect("sqlite::memory:").await.unwrap();
        store.record_samples(&[reading("1", "setup", 10, 25.0)]).await.unwrap();

        store.record_samples(&[reading("1", "setup", 10, 99.0), reading("1", "setup", 10, 98.0)]).await.unwrap();

        assert_eq!(store.samples_of_run("1").await.unwrap(), [reading("1", "setup", 10, 25.0)]);
    }

    #[tokio::test]
    async fn given_more_readings_than_one_chunk_when_recorded_then_all_are_stored() {
        let store = SqliteCiStore::connect("sqlite::memory:").await.unwrap();
        let rows: Vec<CiSample> = (0..1200).map(|t| reading("1", "android", t, 50.0)).collect();

        store.record_samples(&rows).await.unwrap();

        assert_eq!(store.samples_of_run("1").await.unwrap().len(), 1200);
    }
}
