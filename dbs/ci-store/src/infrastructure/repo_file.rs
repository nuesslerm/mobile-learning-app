use std::collections::BTreeMap;
use std::path::Path;

use sea_orm::{ConnectionTrait, DatabaseTransaction, DbErr, EntityTrait, QuerySelect, TransactionTrait, TryInsertResult};
use serde_json::Value;

use super::entities as e;
use super::repo::SqliteCiStore;
use super::repo_plan;
use crate::application::ports::StoreError;
use crate::application::ports::file::StoreFile;

fn backend(e: DbErr) -> StoreError {
    StoreError::Backend(e.to_string())
}

/// SQLite caps bound variables per statement, so rows go in small chunks.
const CHUNK: usize = 500;

/// (table, the readable name a person's SQL may use for it).
const NAMES: [(&str, &str); 22] = [
    ("CI_RUN", "runs"),
    ("CI_JOB", "jobs"),
    ("CI_STEP", "steps"),
    ("CI_COMMAND", "commands"),
    ("CI_TASK", "tasks"),
    ("CI_UNIT", "units"),
    ("CI_TEST", "tests"),
    ("CI_TEST_STEP", "test_steps"),
    ("CI_TEST_TOTAL", "test_totals"),
    ("CI_CACHE_EVENT", "cache_events"),
    ("CI_CONCURRENCY", "concurrency_samples"),
    ("CI_SAMPLE", "runner_samples"),
    ("CI_METRIC", "metrics"),
    ("CI_PLAN", "plans"),
    ("CI_PLAN_JOB", "plan_jobs"),
    ("CI_PLAN_TARGET", "plan_targets"),
    ("CI_USE_CASE", "use_cases"),
    ("CI_SCREEN", "screens"),
    ("CACHE_BUDGET", "cache_budgets"),
    ("TEST_RESULTS", "harness_results"),
    ("WF_USAGE", "command_usage"),
    ("HEALTH_REPORTS", "reports"),
];

/// Copies the rows of each table from one store to the other, leaving a row whose key is stored as it is; answers how many were new.
macro_rules! copy_rows {
    ($from:expr, $to:expr, $($module:ident),+ $(,)?) => {{
        let mut added = 0;
        $(
            let rows = e::$module::Entity::find().all($from).await.map_err(backend)?;
            for chunk in rows.chunks(CHUNK) {
                let models = chunk.iter().cloned().map(e::$module::ActiveModel::from);
                if let TryInsertResult::Inserted(new) = e::$module::Entity::insert_many(models).on_conflict_do_nothing().exec_without_returning($to).await.map_err(backend)? {
                    added += new;
                }
            }
        )+
        added
    }};
}

/// Every plan of `from` takes the place of the plan `tx` holds of the same run.
async fn replace_plans(from: &SqliteCiStore, tx: &DatabaseTransaction) -> Result<(), StoreError> {
    let runs: Vec<String> = e::ci_plan::Entity::find().select_only().column(e::ci_plan::Column::RunId).into_tuple().all(&from.db).await.map_err(backend)?;
    for run in runs {
        repo_plan::forget(tx, &run).await.map_err(backend)?;
    }
    Ok(())
}

#[async_trait::async_trait]
impl StoreFile for SqliteCiStore {
    async fn import(&self, from: &Path) -> Result<u64, StoreError> {
        let other = SqliteCiStore::open(from).await?;
        let tx = self.db.begin().await.map_err(backend)?;
        replace_plans(&other, &tx).await?;
        let added = copy_rows!(
            &other.db, &tx, ci_run, ci_job, ci_step, ci_command, ci_task, ci_cache_event, ci_unit, ci_test, ci_test_step, ci_test_total, ci_concurrency, ci_sample, ci_metric, ci_plan, ci_plan_job,
            ci_plan_target, ci_use_case, ci_screen, cache_budget, test_result, wf_usage, health_report,
        );
        tx.commit().await.map_err(backend)?;
        other.close().await?;
        Ok(added)
    }

    async fn row_counts(&self) -> Result<BTreeMap<String, u64>, StoreError> {
        let mut counts = BTreeMap::new();
        for (table, _) in NAMES {
            let rows = self.rows(&format!("SELECT COUNT(*) AS n FROM {table}")).await?;
            counts.insert(table.to_string(), rows.first().and_then(|row| row["n"].as_u64()).unwrap_or(0));
        }
        Ok(counts)
    }

    async fn compact(&self) -> Result<(), StoreError> {
        self.db.execute_unprepared("VACUUM").await.map(|_| ()).map_err(backend)
    }

    async fn ask(&self, sql: &str) -> Result<Vec<Value>, StoreError> {
        for (table, name) in NAMES {
            self.db.execute_unprepared(&format!("CREATE TEMP VIEW IF NOT EXISTS {name} AS SELECT * FROM main.{table}")).await.map_err(backend)?;
        }
        self.db.execute_unprepared("PRAGMA query_only = ON").await.map_err(backend)?;
        let rows = self.rows(sql).await;
        self.db.execute_unprepared("PRAGMA query_only = OFF").await.map_err(backend)?;
        rows
    }
}

#[cfg(test)]
mod tests {
    use sea_orm::{ColumnTrait, QueryFilter};
    use serde_json::json;

    use super::*;
    use crate::application::ports::{CiReport, CiWriter};
    use crate::application::ports::plan::{PlanReader, PlanWriter};
    use crate::application::ports::units::UnitsWriter;
    use crate::domain::records::{CiRun, CiTask};
    use crate::domain::rows::WfUsage;
    use crate::infrastructure::repo_plan::tests::plan;

    struct Files(std::path::PathBuf);

    impl Files {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("ci-store-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Files(dir)
        }

        async fn store(&self, name: &str) -> SqliteCiStore {
            SqliteCiStore::open(&self.0.join(name)).await.unwrap()
        }
    }

    impl Drop for Files {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn task(hash: &str, ms: i64) -> CiTask {
        serde_json::from_value(json!({"run_id": "7", "task": "a:unit", "hash": hash, "sha": "abc", "ts": 1, "job": "tests 1/1", "outcome": "ran", "ms": ms, "passed": 1})).unwrap()
    }

    fn report(tasks: Vec<CiTask>) -> CiReport {
        CiReport { tasks, ..CiReport::default() }
    }

    #[tokio::test]
    async fn given_a_job_file_when_imported_twice_then_its_rows_of_every_kind_are_added_once_and_a_stored_row_keeps_its_values() {
        // Given a shared file with one task, and a job file with that task at another time, a second task and a usage row
        let files = Files::new("import");
        let shared = files.store("shared.sqlite").await;
        shared.write(&report(vec![task("h1", 10)])).await.unwrap();
        let job = files.store("job.sqlite").await;
        job.write(&report(vec![task("h1", 99), task("h2", 20)])).await.unwrap();
        job.record_wf_usage(&WfUsage::from_json("k".into(), 1, &json!({"command": "wf run"}).as_object().unwrap().clone())).await.unwrap();
        job.close().await.unwrap();
        // When the job file is imported twice
        let added = (shared.import(&files.0.join("job.sqlite")).await.unwrap(), shared.import(&files.0.join("job.sqlite")).await.unwrap());
        // Then the two new rows came in once, and the stored task kept its time
        assert_eq!(added, (2, 0));
        let counts = shared.row_counts().await.unwrap();
        assert_eq!((counts["CI_TASK"], counts["WF_USAGE"], counts["CI_JOB"]), (2, 1, 0));
        assert_eq!(shared.ask("SELECT hash, ms FROM tasks ORDER BY hash").await.unwrap(), [json!({"hash": "h1", "ms": 10}), json!({"hash": "h2", "ms": 20})]);
        assert_eq!(shared.ask("SELECT COUNT(*) AS n FROM command_usage").await.unwrap(), [json!({"n": 1})]);
    }

    #[tokio::test]
    async fn given_a_run_planned_again_when_its_job_file_is_imported_then_its_new_plan_replaces_the_old_one() {
        // Given a stored plan of two targets and a job file whose plan of the same run has one
        let files = Files::new("plans");
        let shared = files.store("shared.sqlite").await;
        shared.record_plan(&plan("7", &["a:unit", "b:unit"])).await.unwrap();
        shared.record_plan(&plan("6", &["a:unit"])).await.unwrap();
        let job = files.store("job.sqlite").await;
        job.record_plan(&plan("7", &["c:unit"])).await.unwrap();
        job.close().await.unwrap();
        // When it is imported, then the run has the new plan alone and the other run keeps its own
        shared.import(&files.0.join("job.sqlite")).await.unwrap();
        assert_eq!(shared.plan("7").await.unwrap(), Some(plan("7", &["c:unit"])));
        assert_eq!(shared.plan("6").await.unwrap(), Some(plan("6", &["a:unit"])));
    }

    #[tokio::test]
    async fn given_dropped_rows_when_compacted_then_the_file_shrinks_and_keeps_the_rest() {
        // Given a file most of whose rows were dropped
        let files = Files::new("compact");
        let store = files.store("shared.sqlite").await;
        store.write(&report((0..4000).map(|i| task(&format!("{i:064}"), i)).collect())).await.unwrap();
        e::ci_task::Entity::delete_many().filter(e::ci_task::Column::Ms.gt(0)).exec(&store.db).await.unwrap();
        let size = || std::fs::metadata(files.0.join("shared.sqlite")).unwrap().len();
        let before = size();
        // When it is compacted, then it takes less space and the kept row is there
        store.compact().await.unwrap();
        assert!(size() < before / 2, "{before} -> {}", size());
        assert_eq!(store.ask("SELECT ms FROM CI_TASK").await.unwrap(), [json!({"ms": 0})]);
    }

    #[tokio::test]
    async fn given_a_persons_sql_when_asked_then_every_readable_name_answers_and_a_write_is_refused() {
        // Given a stored run
        let files = Files::new("ask");
        let store = files.store("shared.sqlite").await;
        let run: CiRun = serde_json::from_value(json!({"run_id": "7", "jobs": 3})).unwrap();
        store.write(&CiReport { run: Some(run), ..CiReport::default() }).await.unwrap();
        // When each table is asked for by its readable name, then each answers
        for (_, name) in NAMES {
            store.ask(&format!("SELECT COUNT(*) AS n FROM {name}")).await.unwrap_or_else(|why| panic!("{name}: {why}"));
        }
        // And a statement that writes fails and leaves the row, while the store itself can write after it
        assert!(store.ask("DELETE FROM CI_RUN").await.is_err());
        assert_eq!(store.ask("SELECT run_id, jobs FROM runs").await.unwrap(), [json!({"run_id": "7", "jobs": 3})]);
        store.write(&report(vec![task("h1", 1)])).await.unwrap();
    }
}
