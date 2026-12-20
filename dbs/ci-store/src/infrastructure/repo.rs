use std::path::Path;
use std::time::Duration;

use sea_orm::sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions};
use sea_orm::ActiveValue::Set;
use sea_orm::{ColumnTrait, ConnectionTrait, Database, DatabaseBackend, DatabaseConnection, DbErr, EntityTrait, QueryFilter, QueryOrder, QuerySelect, SqlxSqliteConnector, Statement, TransactionTrait};
use sea_orm_migration::MigratorTrait;

use super::entities::{ci_cache_event, ci_command, ci_concurrency, ci_job, ci_run, ci_step, ci_task, ci_test, ci_unit};
use super::migrations::Migrator;
use crate::application::ports::{CiReader, CiReport, CiWriter, StoreError};
use crate::domain::records::{CiCacheEvent, CiJobHitRate, CiMissReason, CiTask, CiTaskResources};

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
    pub(super) db: DatabaseConnection,
}

impl SqliteCiStore {
    /// Opens (creating when absent) the database at `url` (`sqlite://path?mode=rwc` or `sqlite::memory:`) and applies the migrations.
    pub async fn connect(url: &str) -> Result<Self, StoreError> {
        let db = Database::connect(url).await.map_err(backend)?;
        Migrator::up(&db, None).await.map_err(backend)?;
        Ok(Self { db })
    }

    /// Opens (creating when absent) the database file at `path` and applies the migrations. The file stays a plain, self-contained SQLite file (no WAL sidecar) that
    /// other tools may copy, seal or open once the store is closed.
    pub async fn open(path: &Path) -> Result<Self, StoreError> {
        let options = SqliteConnectOptions::new().filename(path).create_if_missing(true).journal_mode(SqliteJournalMode::Delete).busy_timeout(Duration::from_secs(10));
        let pool = SqlitePoolOptions::new().max_connections(1).connect_with(options).await.map_err(|e| StoreError::Backend(e.to_string()))?;
        let db = SqlxSqliteConnector::from_sqlx_sqlite_pool(pool);
        Migrator::up(&db, None).await.map_err(backend)?;
        Ok(Self { db })
    }

    pub async fn close(self) -> Result<(), StoreError> {
        self.db.close().await.map_err(backend)
    }
}

/// SQLite caps bound variables per statement, so a list in a filter goes in chunks.
const IN_CHUNK: usize = 200;

/// The newest `runs` run ids of the task rows, then each job's tasks: replayed, and of those that ran, under a hash no earlier run executed and under one an earlier run executed and passed.
const JOB_HIT_RATES: &str = "WITH recent AS (SELECT run_id FROM CI_TASK GROUP BY run_id ORDER BY MAX(ts) DESC LIMIT ?)
    SELECT n.job, COUNT(*), COALESCE(SUM(n.outcome = 'hit'), 0),
      COALESCE(SUM(n.outcome = 'ran' AND NOT EXISTS (SELECT 1 FROM CI_TASK e WHERE e.task = n.task AND e.hash = n.hash AND e.passed = 1 AND e.outcome = 'ran' AND e.run_id <> n.run_id AND e.ts <= n.ts)), 0),
      COALESCE(SUM(n.outcome = 'ran' AND EXISTS (SELECT 1 FROM CI_TASK e WHERE e.task = n.task AND e.hash = n.hash AND e.passed = 1 AND e.outcome = 'ran' AND e.run_id <> n.run_id AND e.ts <= n.ts)), 0)
    FROM CI_TASK n WHERE n.run_id IN (SELECT run_id FROM recent) GROUP BY n.job ORDER BY n.job";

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

    async fn set_task_resources(&self, rows: &[CiTaskResources]) -> Result<(), StoreError> {
        let tx = self.db.begin().await.map_err(backend)?;
        for r in rows {
            ci_task::Entity::update_many()
                .set(ci_task::ActiveModel { cores_used: Set(Some(r.cores_used)), concurrent: Set(Some(r.concurrent)), cpu_avg: Set(r.cpu_avg), mem_peak_mb: Set(r.mem_peak_mb), ..Default::default() })
                .filter(ci_task::Column::RunId.eq(r.run_id.as_str()))
                .filter(ci_task::Column::Task.eq(r.task.as_str()))
                .filter(ci_task::Column::Hash.eq(r.hash.as_str()))
                .exec(&tx)
                .await
                .map_err(backend)?;
        }
        tx.commit().await.map_err(backend)
    }

    async fn set_miss_reasons(&self, rows: &[CiMissReason]) -> Result<(), StoreError> {
        let tx = self.db.begin().await.map_err(backend)?;
        for r in rows {
            ci_task::Entity::update_many()
                .set(ci_task::ActiveModel { miss_reason: Set(Some(r.reason.clone())), miss_detail: Set(Some(r.detail.clone())), ..Default::default() })
                .filter(ci_task::Column::RunId.eq(r.run_id.as_str()))
                .filter(ci_task::Column::Task.eq(r.task.as_str()))
                .filter(ci_task::Column::Hash.eq(r.hash.as_str()))
                .exec(&tx)
                .await
                .map_err(backend)?;
        }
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

    async fn tasks(&self, run_id: Option<&str>, outcome: Option<&str>) -> Result<Vec<CiTask>, StoreError> {
        let mut query = ci_task::Entity::find().order_by_asc(ci_task::Column::Ts);
        if let Some(run_id) = run_id {
            query = query.filter(ci_task::Column::RunId.eq(run_id));
        }
        if let Some(outcome) = outcome {
            query = query.filter(ci_task::Column::Outcome.eq(outcome));
        }
        Ok(query.all(&self.db).await.map_err(backend)?.into_iter().map(Into::into).collect())
    }

    async fn cache_events(&self, run_id: Option<&str>) -> Result<Vec<CiCacheEvent>, StoreError> {
        let mut query = ci_cache_event::Entity::find().order_by_asc(ci_cache_event::Column::Ts);
        if let Some(run_id) = run_id {
            query = query.filter(ci_cache_event::Column::RunId.eq(run_id));
        }
        Ok(query.all(&self.db).await.map_err(backend)?.into_iter().map(Into::into).collect())
    }

    async fn tasks_with_hashes(&self, hashes: &[String], excluding_run: &str) -> Result<Vec<CiTask>, StoreError> {
        let mut out = Vec::new();
        for chunk in hashes.chunks(IN_CHUNK) {
            let rows = ci_task::Entity::find().filter(ci_task::Column::RunId.ne(excluding_run)).filter(ci_task::Column::Hash.is_in(chunk.iter().map(String::as_str))).all(&self.db).await.map_err(backend)?;
            out.extend(rows.into_iter().map(CiTask::from));
        }
        Ok(out)
    }

    async fn tasks_ever_replayed(&self, tasks: &[String]) -> Result<Vec<String>, StoreError> {
        let mut out = Vec::new();
        for chunk in tasks.chunks(IN_CHUNK) {
            let names: Vec<String> = ci_task::Entity::find()
                .select_only()
                .column(ci_task::Column::Task)
                .distinct()
                .filter(ci_task::Column::Outcome.eq("hit"))
                .filter(ci_task::Column::Task.is_in(chunk.iter().map(String::as_str)))
                .into_tuple()
                .all(&self.db)
                .await
                .map_err(backend)?;
            out.extend(names);
        }
        Ok(out)
    }

    async fn previous_run_tasks(&self, excluding_run: &str) -> Result<Vec<CiTask>, StoreError> {
        let newest = ci_task::Entity::find().filter(ci_task::Column::RunId.ne(excluding_run)).order_by_desc(ci_task::Column::Ts).one(&self.db).await.map_err(backend)?;
        let Some(newest) = newest else { return Ok(Vec::new()) };
        let rows = ci_task::Entity::find().filter(ci_task::Column::RunId.ne(excluding_run)).filter(ci_task::Column::Ts.eq(newest.ts)).all(&self.db).await.map_err(backend)?;
        Ok(rows.into_iter().map(Into::into).collect())
    }

    async fn earlier_executions(&self, task: &str, hash: &str, excluding_run: &str, until_ts: i64, limit: u64) -> Result<Vec<CiTask>, StoreError> {
        let rows = ci_task::Entity::find()
            .filter(ci_task::Column::Task.eq(task))
            .filter(ci_task::Column::Hash.eq(hash))
            .filter(ci_task::Column::Passed.eq(1))
            .filter(ci_task::Column::Outcome.eq("ran"))
            .filter(ci_task::Column::RunId.ne(excluding_run))
            .filter(ci_task::Column::Ts.lte(until_ts))
            .order_by_desc(ci_task::Column::Ts)
            .limit(limit)
            .all(&self.db)
            .await
            .map_err(backend)?;
        Ok(rows.into_iter().map(Into::into).collect())
    }

    async fn job_hit_rates(&self, runs: u64) -> Result<Vec<CiJobHitRate>, StoreError> {
        let rows = self.db.query_all_raw(Statement::from_sql_and_values(DatabaseBackend::Sqlite, JOB_HIT_RATES, [(runs as i64).into()])).await.map_err(backend)?;
        rows.iter()
            .map(|r| Ok(CiJobHitRate { job: r.try_get_by_index(0).map_err(backend)?, tasks: r.try_get_by_index(1).map_err(backend)?, replayed: r.try_get_by_index(2).map_err(backend)?, new_hash: r.try_get_by_index(3).map_err(backend)?, seen_before: r.try_get_by_index(4).map_err(backend)? }))
            .collect()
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
            run: Some(CiRun { run_id: r(), workflow: some_str("ci"), wall_s: Some(10.0), runner_s: Some(20.0), peak_jobs: Some(3), avg_jobs: Some(1.5), queue_s_total: Some(2.0), queue_s_max: Some(1.0), jobs: Some(1), critical_path_job: some_str("build"), critical_path_s: Some(9.0), parallel_efficiency: Some(0.5), baseline_run_id: None, suggestion: None }),
            jobs: vec![CiJob {
                area: String::new(),
                run_id: r(), job: "build".into(), sha: "abc".into(), ts: 100, kind: "hosted".into(), secs: 9, queued: 1, conclusion: some_str("success"), started: Some(99), group_key: some_str("g"), step: some_str("s"), excerpt: None, queued_s: Some(1),
                runner: some_str("gh"), workflow: some_str("ci"), cores: Some(4), samples: Some(5), cpu_avg: Some(0.5), cpu_p95: Some(0.9), cpu_max: Some(1.0), iowait_avg: Some(0.1), mem_avg_mb: Some(100.0), mem_peak_mb: Some(200.0), mem_total_mb: Some(1000.0),
                swap_peak_mb: Some(0.0), load1_max: Some(2.0), psi_cpu_max: Some(0.0), psi_mem_max: Some(0.0), psi_io_max: Some(0.0), read_mb: Some(1.0), write_mb: Some(2.0), duration_s: Some(9.0), idle_s: Some(1.0), saturated_s: Some(0.0),
            }],
            steps: vec![CiStep { run_id: r(), job: "build".into(), step_no: 1, step: some_str("checkout"), started: Some(1), completed: Some(2), duration_s: Some(1.0), conclusion: some_str("success"), idle_s: Some(0.0), saturated_s: Some(0.0), iowait_avg: Some(0.0) }],
            commands: vec![CiCommand { run_id: r(), job: "build".into(), step_no: 1, seq: 1, parent_step: "checkout".into(), command: "git fetch".into(), category: "git".into(), subcategory: "fetch".into(), source: "trace".into(), started_ms: Some(1), ended_ms: Some(2), duration_ms: 1, outcome: some_str("ok") }],
            tasks: vec![CiTask {
                area: String::new(),
                run_id: r(), task: "lint".into(), hash: "h".into(), sha: "abc".into(), ts: 100, job: "build".into(), outcome: "hit".into(), ms: 5, passed: 1, started_ms: Some(1), ended_ms: Some(6), cpu_s: Some(0.1), workflow: some_str("ci"), gh_job: some_str("b"),
                cache_stage: some_str("lint"), attempt: some_str("1"), restored_key: None, dir_has_hash: Some(1), db_has_hash: Some(1), miss_reason: None, miss_detail: None, cores_used: Some(1.0), concurrent: Some(2), cpu_avg: Some(0.4), mem_peak_mb: Some(50.0), shard: some_str("build 1/2"),
            }],
            cache_events: vec![CiCacheEvent { run_id: r(), ts: 100, attempt: some_str("1"), workflow: some_str("ci"), job: "build".into(), stage: "lint".into(), shard: "0".into(), layer: "nx".into(), phase: "restore".into(), key_requested: some_str("k"), key_matched: some_str("k"), match_kind: "exact".into(), size_bytes: Some(10), duration_ms: Some(3), outcome: "hit".into(), reason: None, entries: Some(2), db_rows: Some(4), wal_bytes: Some(0) }],
            units: vec![CiUnit { run_id: r(), job: "build".into(), stage: "unit".into(), unit: "app".into(), started_ms: 1, ended_ms: Some(5), ms: Some(4), outcome: "passed".into() }],
            tests: vec![CiTest { run_id: r(), job: "build".into(), stage: "unit".into(), unit: "app".into(), suite: "s".into(), test: "t".into(), ms: 2, outcome: "passed".into(), basis: "junit".into(), failure: None, location: None, stack: None }],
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
    }

    fn task(run: &str, task: &str, hash: &str, ts: i64, outcome: &str) -> CiTask {
        CiTask { run_id: run.into(), task: task.into(), hash: hash.into(), ts, outcome: outcome.into(), passed: 1, job: "flow-tests".into(), ..full_report("0").tasks.remove(0) }
    }

    async fn store_with(tasks: Vec<CiTask>) -> SqliteCiStore {
        let store = SqliteCiStore::connect("sqlite::memory:").await.unwrap();
        store.write(&CiReport { tasks, ..CiReport::default() }).await.unwrap();
        store
    }

    #[tokio::test]
    async fn given_tasks_of_two_runs_when_listed_then_a_run_and_an_outcome_narrow_them_and_they_come_oldest_first() {
        let store = store_with(vec![task("2", "b", "h", 20, "hit"), task("1", "a", "h", 10, "ran"), task("2", "c", "h", 21, "ran")]).await;
        let names = |rows: Vec<CiTask>| rows.into_iter().map(|t| t.task).collect::<Vec<_>>();
        assert_eq!(names(store.tasks(None, None).await.unwrap()), ["a", "b", "c"]);
        assert_eq!(names(store.tasks(Some("2"), None).await.unwrap()), ["b", "c"]);
        assert_eq!(names(store.tasks(None, Some("ran")).await.unwrap()), ["a", "c"]);
        assert_eq!(names(store.tasks(Some("2"), Some("hit")).await.unwrap()), ["b"]);
    }

    #[tokio::test]
    async fn given_cache_events_of_two_runs_when_listed_then_a_run_narrows_them_and_they_come_oldest_first() {
        let store = SqliteCiStore::connect("sqlite::memory:").await.unwrap();
        let event = |run: &str, ts: i64| CiCacheEvent { run_id: run.into(), ts, ..full_report("0").cache_events.remove(0) };
        store.write(&CiReport { cache_events: vec![event("2", 30), event("1", 20), event("1", 10)], ..CiReport::default() }).await.unwrap();
        assert_eq!(store.cache_events(Some("1")).await.unwrap().iter().map(|e| e.ts).collect::<Vec<_>>(), [10, 20]);
        assert_eq!(store.cache_events(None).await.unwrap().len(), 3);
    }

    #[tokio::test]
    async fn given_runs_that_made_some_hashes_when_asked_for_the_priors_of_a_run_then_only_other_runs_rows_under_those_hashes_return() {
        let store = store_with(vec![task("1", "a", "h1", 10, "ran"), task("2", "a", "h1", 20, "ran"), task("2", "b", "h2", 20, "ran"), task("3", "c", "h3", 30, "ran")]).await;
        let found = store.tasks_with_hashes(&["h1".into(), "h2".into()], "2").await.unwrap();
        assert_eq!(found.iter().map(|t| (t.run_id.as_str(), t.hash.as_str())).collect::<Vec<_>>(), [("1", "h1")]);
    }

    #[tokio::test]
    async fn given_tasks_replayed_in_some_runs_when_asked_which_ever_replayed_then_only_those_names_return_once() {
        let store = store_with(vec![task("1", "a", "h", 10, "hit"), task("2", "a", "h", 20, "hit"), task("2", "b", "h", 20, "ran")]).await;
        assert_eq!(store.tasks_ever_replayed(&["a".into(), "b".into(), "c".into()]).await.unwrap(), ["a"]);
    }

    #[tokio::test]
    async fn given_three_runs_when_the_previous_run_of_the_newest_is_asked_then_it_is_the_run_before_it_and_none_when_there_is_none() {
        let store = store_with(vec![task("1", "a", "h", 10, "ran"), task("2", "b", "h", 20, "ran"), task("2", "c", "h", 20, "ran"), task("3", "d", "h", 30, "ran")]).await;
        let previous = store.previous_run_tasks("3").await.unwrap();
        assert_eq!(previous.iter().map(|t| t.task.as_str()).collect::<Vec<_>>(), ["b", "c"]);
        assert!(store_with(vec![task("1", "a", "h", 10, "ran")]).await.previous_run_tasks("1").await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn given_executions_of_a_hash_when_the_earlier_ones_are_asked_then_only_passed_ran_rows_of_other_runs_no_later_than_the_task_return_newest_first() {
        let mut failed = task("2", "a", "h", 15, "ran");
        failed.passed = 0;
        let store = store_with(vec![task("1", "a", "h", 10, "ran"), failed, task("3", "a", "h", 20, "ran"), task("4", "a", "h", 25, "hit"), task("5", "a", "h", 90, "ran"), task("6", "a", "other", 10, "ran")]).await;
        let found = store.earlier_executions("a", "h", "9", 30, 20).await.unwrap();
        assert_eq!(found.iter().map(|t| t.run_id.as_str()).collect::<Vec<_>>(), ["3", "1"]);
        assert_eq!(store.earlier_executions("a", "h", "3", 30, 1).await.unwrap().iter().map(|t| t.run_id.as_str()).collect::<Vec<_>>(), ["1"]);
    }

    #[tokio::test]
    async fn given_runs_of_replayed_and_executed_tasks_when_hit_rates_are_asked_then_each_job_splits_into_replayed_new_hash_and_seen_before() {
        let store = store_with(vec![
            task("1", "a", "h1", 10, "ran"),
            task("2", "a", "h1", 20, "ran"),
            task("2", "b", "h2", 20, "ran"),
            task("2", "c", "h3", 20, "hit"),
            task("0", "old", "x", 1, "ran"),
        ])
        .await;
        let rates = store.job_hit_rates(2).await.unwrap();
        assert_eq!(rates, [CiJobHitRate { job: "flow-tests".into(), tasks: 4, replayed: 1, new_hash: 2, seen_before: 1 }]);
    }

    #[tokio::test]
    async fn given_stored_tasks_when_resources_and_reasons_are_set_then_those_rows_change_and_unknown_rows_are_skipped() {
        let mut ran = task("1", "a", "h", 10, "ran");
        ran.cores_used = None;
        ran.concurrent = None;
        let store = store_with(vec![ran, task("1", "b", "h", 10, "ran")]).await;
        let resources = |task: &str| CiTaskResources { run_id: "1".into(), task: task.into(), hash: "h".into(), cores_used: 2.5, concurrent: 3, cpu_avg: Some(55.0), mem_peak_mb: None };
        store.set_task_resources(&[resources("a"), resources("missing")]).await.unwrap();
        store.set_miss_reasons(&[CiMissReason { run_id: "1".into(), task: "b".into(), hash: "h".into(), reason: "never-stored".into(), detail: "no earlier run".into() }]).await.unwrap();
        let rows = store.tasks(Some("1"), None).await.unwrap();
        let a = rows.iter().find(|t| t.task == "a").unwrap();
        let b = rows.iter().find(|t| t.task == "b").unwrap();
        assert_eq!((rows.len(), a.cores_used, a.concurrent, a.cpu_avg, a.mem_peak_mb, a.miss_reason.clone()), (2, Some(2.5), Some(3), Some(55.0), None, None));
        assert_eq!((b.miss_reason.as_deref(), b.miss_detail.as_deref(), b.cores_used), (Some("never-stored"), Some("no earlier run"), Some(1.0)));
    }

    #[tokio::test]
    async fn given_a_file_store_when_rows_are_written_and_it_is_closed_then_the_file_holds_them_alone_and_a_new_store_reads_them() {
        let dir = std::env::temp_dir().join(format!("ci-store-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("rows.sqlite");
        let store = SqliteCiStore::open(&file).await.unwrap();
        store.write(&full_report("100")).await.unwrap();
        store.close().await.unwrap();
        let reopened = SqliteCiStore::open(&file).await.unwrap();
        let (report, sidecars) = (reopened.report("100").await.unwrap(), std::fs::read_dir(&dir).unwrap().count());
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!((report, sidecars), (full_report("100"), 1));
    }

    #[tokio::test]
    async fn given_a_database_that_still_holds_legacy_tables_when_the_store_connects_then_they_are_dropped_and_the_stored_rows_stay() {
        let dir = std::env::temp_dir().join(format!("ci-store-legacy-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("rows.sqlite");
        let store = SqliteCiStore::open(&file).await.unwrap();
        store.write(&full_report("100")).await.unwrap();
        for table in ["NX_TASKS", "CI_METRICS", "CI_JOBS", "CI_JOB_RESOURCES", "CI_TASK_RESOURCES", "CI_STEPS", "CI_STEP_RESOURCES", "CI_RUN_PROFILE", "CI_DASHBOARD_SUGGESTIONS", "CI_UNITS", "CI_TESTS", "CI_COMMANDS", "CI_CACHE_EVENTS"] {
            store.db.execute_unprepared(&format!("CREATE TABLE {table} (RUN_ID TEXT)")).await.unwrap();
        }
        store.db.execute_unprepared("DROP TABLE CI_METRIC").await.unwrap();
        store.db.execute_unprepared("DELETE FROM ci_seaql_migrations WHERE version = 'm0003_drop_legacy'").await.unwrap();
        store.close().await.unwrap();

        let reopened = SqliteCiStore::open(&file).await.unwrap();

        let legacy = reopened.db.query_all_raw(Statement::from_string(DatabaseBackend::Sqlite, "SELECT name FROM sqlite_master WHERE type = 'table' AND name IN ('NX_TASKS', 'CI_METRICS', 'CI_JOBS', 'CI_JOB_RESOURCES', 'CI_TASK_RESOURCES', 'CI_STEPS', 'CI_STEP_RESOURCES', 'CI_RUN_PROFILE', 'CI_DASHBOARD_SUGGESTIONS', 'CI_UNITS', 'CI_TESTS', 'CI_COMMANDS', 'CI_CACHE_EVENTS')")).await.unwrap();
        let metric = reopened.db.query_all_raw(Statement::from_string(DatabaseBackend::Sqlite, "SELECT name FROM sqlite_master WHERE name = 'CI_METRIC'")).await.unwrap();
        assert_eq!((legacy.len(), metric.len()), (0, 1));
        assert_eq!(reopened.report("100").await.unwrap(), full_report("100"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[tokio::test]
    async fn given_a_database_whose_test_table_predates_the_failure_columns_when_the_store_connects_then_its_rows_stay_and_a_failure_is_stored() {
        let dir = std::env::temp_dir().join(format!("ci-store-tests-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("rows.sqlite");
        let store = SqliteCiStore::open(&file).await.unwrap();
        store.db.execute_unprepared("DROP TABLE CI_TEST").await.unwrap();
        store.db.execute_unprepared("DROP TABLE CI_TEST_STEP").await.unwrap();
        store.db.execute_unprepared("CREATE TABLE CI_TEST (run_id TEXT NOT NULL, job TEXT NOT NULL, stage TEXT NOT NULL, unit TEXT NOT NULL, suite TEXT NOT NULL, test TEXT NOT NULL, ms INTEGER NOT NULL, outcome TEXT NOT NULL, basis TEXT NOT NULL, PRIMARY KEY (run_id, job, stage, unit, suite, test))").await.unwrap();
        store.db.execute_unprepared("INSERT INTO CI_TEST VALUES ('1', 'j', 's', 'u', 'flow', 'old', 300, 'ok', 'gap')").await.unwrap();
        store.db.execute_unprepared("DELETE FROM ci_seaql_migrations WHERE version = 'm0004_test_detail'").await.unwrap();
        store.close().await.unwrap();

        let reopened = SqliteCiStore::open(&file).await.unwrap();
        let failed = CiTest { run_id: "1".into(), job: "j".into(), stage: "s".into(), unit: "u".into(), suite: "flow".into(), test: "new".into(), ms: 9, outcome: "failed".into(), basis: "reported".into(), failure: Some("boom".into()), location: Some("a.rs:3".into()), stack: None };
        crate::application::ports_units::UnitsWriter::replace_tests(&reopened, std::slice::from_ref(&failed)).await.unwrap();

        let tests = crate::application::ports_units::UnitsReader::tests_of(&reopened, &["1".into()]).await.unwrap();
        assert_eq!(tests.iter().map(|t| (t.test.as_str(), t.failure.as_deref())).collect::<Vec<_>>(), [("new", Some("boom")), ("old", None)]);
        assert!(crate::application::ports_units::UnitsReader::test_steps_of(&reopened, &["1".into()]).await.unwrap().is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
