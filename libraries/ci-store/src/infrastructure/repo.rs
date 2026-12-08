use sea_orm::{ColumnTrait, Database, DatabaseConnection, DbErr, EntityTrait, QueryFilter, QueryOrder, QuerySelect, TransactionTrait};
use sea_orm_migration::MigratorTrait;

use super::entities::{ci_cache_event, ci_command, ci_concurrency, ci_job, ci_run, ci_step, ci_task, ci_test, ci_unit};
use super::migrations::Migrator;
use crate::application::ports::{CiReader, CiReport, CiWriter, StoreError};
use crate::domain::records::CiRun;

fn backend(e: DbErr) -> StoreError {
    StoreError::Backend(e.to_string())
}

/// SQLite caps bound variables per statement, so rows go in small chunks.
const CHUNK: usize = 500;

/// Inserts the rows of one table, leaving rows whose primary key is already stored untouched.
macro_rules! insert_ignore {
    ($tx:expr, $module:ident, $rows:expr) => {
        for chunk in $rows.chunks(CHUNK) {
            let models = chunk.iter().cloned().map($module::ActiveModel::from);
            $module::Entity::insert_many(models).on_conflict_do_nothing().exec($tx).await.map_err(backend)?;
        }
    };
}

macro_rules! rows_of {
    ($db:expr, $module:ident, $run_id:expr) => {
        $module::Entity::find().filter($module::Column::RunId.eq($run_id)).all($db).await.map_err(backend)?.into_iter().map(Into::into).collect()
    };
}

/// The SeaORM adapter over one SQLite file.
pub struct SqliteCiStore {
    db: DatabaseConnection,
}

impl SqliteCiStore {
    /// Opens (creating when absent) the database at `url` (`sqlite://path?mode=rwc` or `sqlite::memory:`) and applies the migrations.
    pub async fn connect(url: &str) -> Result<Self, StoreError> {
        let db = Database::connect(url).await.map_err(backend)?;
        Migrator::up(&db, None).await.map_err(backend)?;
        Ok(Self { db })
    }
}

#[async_trait::async_trait]
impl CiWriter for SqliteCiStore {
    async fn write(&self, report: &CiReport) -> Result<(), StoreError> {
        let tx = self.db.begin().await.map_err(backend)?;
        if let Some(run) = &report.run {
            ci_run::Entity::insert(ci_run::ActiveModel::from(run.clone())).on_conflict_do_nothing().exec(&tx).await.map_err(backend)?;
        }
        insert_ignore!(&tx, ci_job, report.jobs);
        insert_ignore!(&tx, ci_step, report.steps);
        insert_ignore!(&tx, ci_command, report.commands);
        insert_ignore!(&tx, ci_task, report.tasks);
        insert_ignore!(&tx, ci_cache_event, report.cache_events);
        insert_ignore!(&tx, ci_unit, report.units);
        insert_ignore!(&tx, ci_test, report.tests);
        insert_ignore!(&tx, ci_concurrency, report.concurrency);
        tx.commit().await.map_err(backend)
    }
}

#[async_trait::async_trait]
impl CiReader for SqliteCiStore {
    async fn report(&self, run_id: &str) -> Result<CiReport, StoreError> {
        let run = ci_run::Entity::find_by_id(run_id).one(&self.db).await.map_err(backend)?;
        Ok(CiReport {
            run: run.map(Into::into),
            jobs: rows_of!(&self.db, ci_job, run_id),
            steps: rows_of!(&self.db, ci_step, run_id),
            commands: rows_of!(&self.db, ci_command, run_id),
            tasks: rows_of!(&self.db, ci_task, run_id),
            cache_events: rows_of!(&self.db, ci_cache_event, run_id),
            units: rows_of!(&self.db, ci_unit, run_id),
            tests: rows_of!(&self.db, ci_test, run_id),
            concurrency: rows_of!(&self.db, ci_concurrency, run_id),
        })
    }

    async fn recent_runs(&self, limit: u64) -> Result<Vec<CiRun>, StoreError> {
        let rows = ci_run::Entity::find().order_by_desc(ci_run::Column::RunId).limit(limit).all(&self.db).await.map_err(backend)?;
        Ok(rows.into_iter().map(Into::into).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::records::*;

    fn some_str(s: &str) -> Option<String> {
        Some(s.into())
    }

    fn full_report(run_id: &str) -> CiReport {
        let r = || run_id.to_string();
        CiReport {
            run: Some(CiRun { run_id: r(), workflow: some_str("ci"), wall_s: Some(10.0), runner_s: Some(20.0), peak_jobs: Some(3), avg_jobs: Some(1.5), queue_s_total: Some(2.0), queue_s_max: Some(1.0), jobs: Some(1), critical_path_job: some_str("build"), critical_path_s: Some(9.0), parallel_efficiency: Some(0.5) }),
            jobs: vec![CiJob {
                run_id: r(), job: "build".into(), sha: "abc".into(), ts: 100, kind: "hosted".into(), secs: 9, queued: 1, conclusion: some_str("success"), started: Some(99), group_key: some_str("g"), step: some_str("s"), excerpt: None, queued_s: Some(1),
                runner: some_str("gh"), workflow: some_str("ci"), cores: Some(4), samples: Some(5), cpu_avg: Some(0.5), cpu_p95: Some(0.9), cpu_max: Some(1.0), iowait_avg: Some(0.1), mem_avg_mb: Some(100.0), mem_peak_mb: Some(200.0), mem_total_mb: Some(1000.0),
                swap_peak_mb: Some(0.0), load1_max: Some(2.0), psi_cpu_max: Some(0.0), psi_mem_max: Some(0.0), psi_io_max: Some(0.0), read_mb: Some(1.0), write_mb: Some(2.0), duration_s: Some(9.0), idle_s: Some(1.0), saturated_s: Some(0.0),
            }],
            steps: vec![CiStep { run_id: r(), job: "build".into(), step_no: 1, step: some_str("checkout"), started: Some(1), completed: Some(2), duration_s: Some(1.0), conclusion: some_str("success"), idle_s: Some(0.0), saturated_s: Some(0.0), iowait_avg: Some(0.0) }],
            commands: vec![CiCommand { run_id: r(), job: "build".into(), step_no: 1, seq: 1, parent_step: "checkout".into(), command: "git fetch".into(), category: "git".into(), subcategory: "fetch".into(), source: "trace".into(), started_ms: Some(1), ended_ms: Some(2), duration_ms: 1, outcome: some_str("ok") }],
            tasks: vec![CiTask {
                run_id: r(), task: "lint".into(), hash: "h".into(), sha: "abc".into(), ts: 100, job: "build".into(), outcome: "hit".into(), ms: 5, passed: 1, started_ms: Some(1), ended_ms: Some(6), cpu_s: Some(0.1), workflow: some_str("ci"), gh_job: some_str("b"),
                cache_stage: some_str("lint"), attempt: some_str("1"), restored_key: None, dir_has_hash: Some(1), db_has_hash: Some(1), miss_reason: None, miss_detail: None, cores_used: Some(1.0), concurrent: Some(2), cpu_avg: Some(0.4), mem_peak_mb: Some(50.0),
            }],
            cache_events: vec![CiCacheEvent { run_id: r(), ts: 100, attempt: some_str("1"), workflow: some_str("ci"), job: "build".into(), stage: "lint".into(), shard: "0".into(), layer: "nx".into(), phase: "restore".into(), key_requested: some_str("k"), key_matched: some_str("k"), match_kind: "exact".into(), size_bytes: Some(10), duration_ms: Some(3), outcome: "hit".into(), reason: None, entries: Some(2), db_rows: Some(4), wal_bytes: Some(0) }],
            units: vec![CiUnit { run_id: r(), job: "build".into(), stage: "unit".into(), unit: "app".into(), started_ms: 1, ended_ms: Some(5), ms: Some(4), outcome: "passed".into() }],
            tests: vec![CiTest { run_id: r(), job: "build".into(), stage: "unit".into(), unit: "app".into(), suite: "s".into(), test: "t".into(), ms: 2, outcome: "passed".into(), basis: "junit".into() }],
            concurrency: vec![CiConcurrency { run_id: r(), phase: "start".into(), ts: 100, workflow: "ci".into(), busy: 1, queued: 0, runs_active: 1, cap: 20, headroom: 19 }],
        }
    }

    #[tokio::test]
    async fn given_a_report_with_every_table_when_written_twice_and_read_back_then_it_round_trips_without_duplicates() {
        let store = SqliteCiStore::connect("sqlite::memory:").await.unwrap();
        let report = full_report("100");
        store.write(&report).await.unwrap();
        store.write(&report).await.unwrap();
        assert_eq!(store.report("100").await.unwrap(), report);
    }

    #[tokio::test]
    async fn given_a_stored_row_when_a_changed_row_with_the_same_key_is_written_then_the_first_row_is_kept() {
        let store = SqliteCiStore::connect("sqlite::memory:").await.unwrap();
        let first = full_report("100");
        let mut second = first.clone();
        second.jobs[0].secs = 999;
        store.write(&first).await.unwrap();
        store.write(&second).await.unwrap();
        assert_eq!(store.report("100").await.unwrap().jobs[0].secs, 9);
    }

    #[tokio::test]
    async fn given_more_rows_than_one_chunk_when_written_then_all_are_stored() {
        let store = SqliteCiStore::connect("sqlite::memory:").await.unwrap();
        let mut report = CiReport::default();
        for i in 0..1200 {
            let mut t = full_report("100").tests.remove(0);
            t.test = format!("t{i}");
            report.tests.push(t);
        }
        store.write(&report).await.unwrap();
        assert_eq!(store.report("100").await.unwrap().tests.len(), 1200);
    }

    #[tokio::test]
    async fn given_two_runs_when_one_is_read_then_only_its_rows_return_and_recent_runs_lists_newest_first() {
        let store = SqliteCiStore::connect("sqlite::memory:").await.unwrap();
        store.write(&full_report("100")).await.unwrap();
        store.write(&full_report("200")).await.unwrap();
        assert_eq!(store.report("200").await.unwrap(), full_report("200"));
        assert_eq!(store.report("999").await.unwrap(), CiReport::default());
        let ids: Vec<_> = store.recent_runs(1).await.unwrap().into_iter().map(|r| r.run_id).collect();
        assert_eq!(ids, ["200"]);
        assert_eq!(store.recent_runs(10).await.unwrap().len(), 2);
    }
}
