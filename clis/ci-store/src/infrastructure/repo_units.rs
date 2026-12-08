use sea_orm::ActiveValue::Set;
use sea_orm::{ColumnTrait, ConnectionTrait, DatabaseBackend, DbErr, EntityTrait, QueryFilter, QueryOrder, Statement, TransactionTrait};

use super::entities::{ci_concurrency, ci_test, ci_unit, health_report, test_result, wf_usage};
use super::repo::SqliteCiStore;
use crate::application::ports::StoreError;
use crate::application::ports_units::{UnitsReader, UnitsWriter};
use crate::domain::records::{CiConcurrency, CiTest, CiUnit};
use crate::domain::rows::{HealthReport, TestResult, WfUsage};

fn backend(e: DbErr) -> StoreError {
    StoreError::Backend(e.to_string())
}

const CHUNK: usize = 500;

/// A unit a stage's second call runs again adds to its row: the unit is the whole of what the stage ran for it.
const UPSERT_UNIT: &str = "INSERT INTO CI_UNIT (run_id, job, stage, unit, started_ms, ended_ms, ms, outcome) VALUES (?, ?, ?, ?, ?, ?, ?, ?)
    ON CONFLICT (run_id, job, stage, unit) DO UPDATE SET
      started_ms = MIN(CI_UNIT.started_ms, CASE WHEN excluded.started_ms > 0 THEN excluded.started_ms ELSE CI_UNIT.started_ms END),
      ended_ms = MAX(COALESCE(CI_UNIT.ended_ms, 0), COALESCE(excluded.ended_ms, 0)),
      ms = CASE WHEN CI_UNIT.outcome = 'running' THEN excluded.ms ELSE COALESCE(CI_UNIT.ms, 0) + COALESCE(excluded.ms, 0) END,
      outcome = CASE WHEN excluded.outcome = 'running' THEN CI_UNIT.outcome
                     WHEN CI_UNIT.outcome = 'running' THEN excluded.outcome
                     WHEN 'failed' IN (CI_UNIT.outcome, excluded.outcome) THEN 'failed'
                     WHEN 'ran' IN (CI_UNIT.outcome, excluded.outcome) THEN 'ran' ELSE 'hit' END";

const REPLACE_TEST: &str = "INSERT OR REPLACE INTO CI_TEST (run_id, job, stage, unit, suite, test, ms, outcome, basis) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)";

const DELETE_RUNNING: &str = "DELETE FROM CI_UNIT WHERE run_id = ? AND job = ? AND stage = ? AND outcome = 'running'";

impl From<test_result::Model> for TestResult {
    fn from(m: test_result::Model) -> Self {
        Self {
            key: m.key, ts: m.ts, run_id: m.run_id, harness: m.harness, suite_or_runbook: m.suite_or_runbook, job_id: m.job_id, sha: m.sha, metro_commit: m.metro_commit, verdict: m.verdict,
            exit_code: m.exit_code, duration_s: m.duration_s, attempt: m.attempt, retry_reason: m.retry_reason, device_or_screen: m.device_or_screen, platform: m.platform, ran_on: m.ran_on,
            steps: m.steps, screenshots: m.screenshots, recordings: m.recordings, goldens_total: m.goldens_total, goldens_failed: m.goldens_failed, warnings: m.warnings, debug_hits: m.debug_hits,
            tests_total: m.tests_total, tests_failed: m.tests_failed, report_path: m.report_path, timing_json: m.timing_json, note: m.note, extra: m.extra,
        }
    }
}

impl From<TestResult> for test_result::ActiveModel {
    fn from(r: TestResult) -> Self {
        Self {
            key: Set(r.key), ts: Set(r.ts), run_id: Set(r.run_id), harness: Set(r.harness), suite_or_runbook: Set(r.suite_or_runbook), job_id: Set(r.job_id), sha: Set(r.sha),
            metro_commit: Set(r.metro_commit), verdict: Set(r.verdict), exit_code: Set(r.exit_code), duration_s: Set(r.duration_s), attempt: Set(r.attempt), retry_reason: Set(r.retry_reason),
            device_or_screen: Set(r.device_or_screen), platform: Set(r.platform), ran_on: Set(r.ran_on), steps: Set(r.steps), screenshots: Set(r.screenshots), recordings: Set(r.recordings),
            goldens_total: Set(r.goldens_total), goldens_failed: Set(r.goldens_failed), warnings: Set(r.warnings), debug_hits: Set(r.debug_hits), tests_total: Set(r.tests_total),
            tests_failed: Set(r.tests_failed), report_path: Set(r.report_path), timing_json: Set(r.timing_json), note: Set(r.note), extra: Set(r.extra),
        }
    }
}

impl From<wf_usage::Model> for WfUsage {
    fn from(m: wf_usage::Model) -> Self {
        Self { key: m.key, ts: m.ts, command: m.command, exit_code: m.exit_code, duration_ms: m.duration_ms, error: m.error, wf_version: m.wf_version, os: m.os, extra: m.extra }
    }
}

impl From<WfUsage> for wf_usage::ActiveModel {
    fn from(r: WfUsage) -> Self {
        Self { key: Set(r.key), ts: Set(r.ts), command: Set(r.command), exit_code: Set(r.exit_code), duration_ms: Set(r.duration_ms), error: Set(r.error), wf_version: Set(r.wf_version), os: Set(r.os), extra: Set(r.extra) }
    }
}

impl From<health_report::Model> for HealthReport {
    fn from(m: health_report::Model) -> Self {
        Self { key: m.key, ts: m.ts, row: m.row }
    }
}

impl From<HealthReport> for health_report::ActiveModel {
    fn from(r: HealthReport) -> Self {
        Self { key: Set(r.key), ts: Set(r.ts), row: Set(r.row) }
    }
}

#[async_trait::async_trait]
impl UnitsWriter for SqliteCiStore {
    async fn record_unit_spans(&self, spans: &[CiUnit]) -> Result<(), StoreError> {
        let tx = self.db.begin().await.map_err(backend)?;
        for u in spans {
            let values = [u.run_id.clone().into(), u.job.clone().into(), u.stage.clone().into(), u.unit.clone().into(), u.started_ms.into(), u.ended_ms.into(), u.ms.into(), u.outcome.clone().into()];
            tx.execute_raw(Statement::from_sql_and_values(DatabaseBackend::Sqlite, UPSERT_UNIT, values)).await.map_err(backend)?;
        }
        for u in spans.iter().filter(|u| u.outcome != "running") {
            tx.execute_raw(Statement::from_sql_and_values(DatabaseBackend::Sqlite, DELETE_RUNNING, [u.run_id.clone().into(), u.job.clone().into(), u.stage.clone().into()])).await.map_err(backend)?;
        }
        tx.commit().await.map_err(backend)
    }

    async fn clear_running_units(&self, run_id: &str, job: &str, stage: &str) -> Result<(), StoreError> {
        self.db.execute_raw(Statement::from_sql_and_values(DatabaseBackend::Sqlite, DELETE_RUNNING, [run_id.into(), job.into(), stage.into()])).await.map_err(backend)?;
        Ok(())
    }

    async fn replace_tests(&self, tests: &[CiTest]) -> Result<(), StoreError> {
        let tx = self.db.begin().await.map_err(backend)?;
        for t in tests {
            let values = [t.run_id.clone().into(), t.job.clone().into(), t.stage.clone().into(), t.unit.clone().into(), t.suite.clone().into(), t.test.clone().into(), t.ms.into(), t.outcome.clone().into(), t.basis.clone().into()];
            tx.execute_raw(Statement::from_sql_and_values(DatabaseBackend::Sqlite, REPLACE_TEST, values)).await.map_err(backend)?;
        }
        tx.commit().await.map_err(backend)
    }

    async fn record_concurrency(&self, rows: &[CiConcurrency]) -> Result<(), StoreError> {
        let tx = self.db.begin().await.map_err(backend)?;
        for chunk in rows.chunks(CHUNK) {
            let models = chunk.iter().cloned().map(ci_concurrency::ActiveModel::from);
            ci_concurrency::Entity::insert_many(models).on_conflict_do_nothing().exec(&tx).await.map_err(backend)?;
        }
        tx.commit().await.map_err(backend)
    }

    async fn record_test_result(&self, row: &TestResult) -> Result<(), StoreError> {
        test_result::Entity::insert(test_result::ActiveModel::from(row.clone())).on_conflict_do_nothing().exec(&self.db).await.map_err(backend)?;
        Ok(())
    }

    async fn record_wf_usage(&self, row: &WfUsage) -> Result<(), StoreError> {
        wf_usage::Entity::insert(wf_usage::ActiveModel::from(row.clone())).on_conflict_do_nothing().exec(&self.db).await.map_err(backend)?;
        Ok(())
    }

    async fn record_health_report(&self, row: &HealthReport) -> Result<(), StoreError> {
        health_report::Entity::insert(health_report::ActiveModel::from(row.clone())).on_conflict_do_nothing().exec(&self.db).await.map_err(backend)?;
        Ok(())
    }
}

#[async_trait::async_trait]
impl UnitsReader for SqliteCiStore {
    async fn units(&self, run_id: Option<&str>) -> Result<Vec<CiUnit>, StoreError> {
        let mut query = ci_unit::Entity::find().order_by_asc(ci_unit::Column::Stage).order_by_asc(ci_unit::Column::Unit);
        if let Some(run_id) = run_id {
            query = query.filter(ci_unit::Column::RunId.eq(run_id));
        }
        Ok(query.all(&self.db).await.map_err(backend)?.into_iter().map(Into::into).collect())
    }

    async fn running_units(&self) -> Result<Vec<CiUnit>, StoreError> {
        let rows = ci_unit::Entity::find().filter(ci_unit::Column::Outcome.eq("running")).order_by_asc(ci_unit::Column::StartedMs).order_by_asc(ci_unit::Column::Unit).all(&self.db).await.map_err(backend)?;
        Ok(rows.into_iter().map(Into::into).collect())
    }

    async fn failed_tests(&self, run_id: &str, job: &str, stage: &str) -> Result<Vec<CiTest>, StoreError> {
        let rows = ci_test::Entity::find()
            .filter(ci_test::Column::RunId.eq(run_id))
            .filter(ci_test::Column::Job.eq(job))
            .filter(ci_test::Column::Stage.eq(stage))
            .filter(ci_test::Column::Outcome.eq("failed"))
            .all(&self.db)
            .await
            .map_err(backend)?;
        Ok(rows.into_iter().map(Into::into).collect())
    }

    async fn concurrency(&self) -> Result<Vec<CiConcurrency>, StoreError> {
        let rows = ci_concurrency::Entity::find().order_by_asc(ci_concurrency::Column::Ts).all(&self.db).await.map_err(backend)?;
        Ok(rows.into_iter().map(Into::into).collect())
    }

    async fn test_results(&self) -> Result<Vec<TestResult>, StoreError> {
        Ok(test_result::Entity::find().order_by_asc(test_result::Column::Ts).order_by_asc(test_result::Column::Key).all(&self.db).await.map_err(backend)?.into_iter().map(Into::into).collect())
    }

    async fn wf_usages(&self) -> Result<Vec<WfUsage>, StoreError> {
        Ok(wf_usage::Entity::find().order_by_asc(wf_usage::Column::Ts).order_by_asc(wf_usage::Column::Key).all(&self.db).await.map_err(backend)?.into_iter().map(Into::into).collect())
    }

    async fn health_reports(&self) -> Result<Vec<HealthReport>, StoreError> {
        Ok(health_report::Entity::find().order_by_asc(health_report::Column::Ts).order_by_asc(health_report::Column::Key).all(&self.db).await.map_err(backend)?.into_iter().map(Into::into).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Map, Value};

    async fn store() -> SqliteCiStore {
        SqliteCiStore::connect("sqlite::memory:").await.unwrap()
    }

    fn span(unit: &str, started: i64, ended: Option<i64>, ms: Option<i64>, outcome: &str) -> CiUnit {
        CiUnit { run_id: "7".into(), job: "flow-tests".into(), stage: "flow-tests".into(), unit: unit.into(), started_ms: started, ended_ms: ended, ms, outcome: outcome.into() }
    }

    #[tokio::test]
    async fn given_a_running_unit_when_its_span_ends_then_the_row_holds_the_outcome_and_time_of_the_end() {
        let store = store().await;
        store.record_unit_spans(&[span("a", 100, None, None, "running")]).await.unwrap();
        assert_eq!(store.running_units().await.unwrap().len(), 1);

        store.record_unit_spans(&[span("a", 100, Some(2100), Some(2000), "ran")]).await.unwrap();

        assert_eq!(store.units(None).await.unwrap(), [span("a", 100, Some(2100), Some(2000), "ran")]);
        assert!(store.running_units().await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn given_an_ended_unit_when_a_second_call_ends_it_again_then_the_times_add_and_a_failure_wins() {
        let store = store().await;
        store.record_unit_spans(&[span("a", 100, Some(1100), Some(1000), "ran")]).await.unwrap();

        store.record_unit_spans(&[span("a", 1200, Some(1700), Some(500), "failed")]).await.unwrap();

        let rows = store.units(Some("7")).await.unwrap();
        assert_eq!((rows[0].started_ms, rows[0].ended_ms, rows[0].ms, rows[0].outcome.as_str()), (100, Some(1700), Some(1500), "failed"));
    }

    #[tokio::test]
    async fn given_a_unit_left_running_when_another_unit_of_its_stage_ends_then_the_left_one_is_dropped() {
        let store = store().await;
        store.record_unit_spans(&[span("lib", 100, None, None, "running"), span("app", 100, None, None, "running")]).await.unwrap();

        store.record_unit_spans(&[span("app", 100, Some(2100), Some(2000), "ran")]).await.unwrap();

        assert_eq!(store.units(None).await.unwrap().iter().map(|u| u.unit.as_str()).collect::<Vec<_>>(), ["app"]);
    }

    #[tokio::test]
    async fn given_running_units_of_two_stages_when_one_stage_is_cleared_then_the_other_stays_and_units_list_by_stage_and_unit() {
        let store = store().await;
        let other = CiUnit { stage: "e2e".into(), ..span("z", 50, None, None, "running") };
        store.record_unit_spans(&[span("b", 100, None, None, "running"), span("a", 90, None, None, "running"), other]).await.unwrap();

        store.clear_running_units("7", "flow-tests", "flow-tests").await.unwrap();

        assert_eq!(store.running_units().await.unwrap().iter().map(|u| u.unit.as_str()).collect::<Vec<_>>(), ["z"]);
    }

    #[tokio::test]
    async fn given_units_of_two_runs_when_listed_then_a_run_narrows_them_and_running_ones_come_oldest_start_first() {
        let store = store().await;
        let of = |run: &str, unit: &str, started: i64| CiUnit { run_id: run.into(), ..span(unit, started, None, None, "running") };
        store.record_unit_spans(&[of("1", "x", 30), of("2", "y", 10), of("2", "w", 20)]).await.unwrap();

        assert_eq!(store.units(Some("2")).await.unwrap().iter().map(|u| u.unit.as_str()).collect::<Vec<_>>(), ["w", "y"]);
        assert_eq!(store.running_units().await.unwrap().iter().map(|u| u.unit.as_str()).collect::<Vec<_>>(), ["y", "w", "x"]);
    }

    fn test(name: &str, ms: i64, outcome: &str) -> CiTest {
        CiTest { run_id: "7".into(), job: "j".into(), stage: "s".into(), unit: "u".into(), suite: "flow".into(), test: name.into(), ms, outcome: outcome.into(), basis: "serial".into() }
    }

    #[tokio::test]
    async fn given_a_failed_test_when_a_retry_replaces_it_then_no_failed_test_remains_and_the_row_holds_the_retry() {
        let store = store().await;
        store.replace_tests(&[test("t1", 900, "failed"), test("t2", 100, "passed")]).await.unwrap();
        assert_eq!(store.failed_tests("7", "j", "s").await.unwrap().iter().map(|t| t.test.as_str()).collect::<Vec<_>>(), ["t1"]);

        store.replace_tests(&[test("t1", 400, "passed")]).await.unwrap();

        assert!(store.failed_tests("7", "j", "s").await.unwrap().is_empty());
        assert!(store.failed_tests("8", "j", "s").await.unwrap().is_empty());
    }

    fn reading(workflow: &str, ts: i64, headroom: i64) -> CiConcurrency {
        CiConcurrency { run_id: "7".into(), phase: "start".into(), ts, workflow: workflow.into(), busy: 1, queued: 0, runs_active: 1, cap: 20, headroom }
    }

    #[tokio::test]
    async fn given_readings_when_one_is_recorded_twice_with_other_values_then_the_first_stays_and_they_list_oldest_first() {
        let store = store().await;
        store.record_concurrency(&[reading("all", 20, 3), reading("ci", 10, 5)]).await.unwrap();

        store.record_concurrency(&[reading("all", 20, 99)]).await.unwrap();

        let rows = store.concurrency().await.unwrap();
        assert_eq!(rows.iter().map(|r| (r.ts, r.headroom)).collect::<Vec<_>>(), [(10, 5), (20, 3)]);
    }

    fn object(json: &str) -> Map<String, Value> {
        serde_json::from_str(json).unwrap()
    }

    #[tokio::test]
    async fn given_a_usage_row_when_stored_twice_under_one_key_then_one_row_holds_its_columns_and_extra() {
        let store = store().await;
        let row = WfUsage::from_json("k".into(), 9, &object(r#"{"command":"ci comment","exit_code":0,"duration_ms":19927,"os":"linux","new_field":true}"#));

        store.record_wf_usage(&row).await.unwrap();
        store.record_wf_usage(&row).await.unwrap();

        assert_eq!(store.wf_usages().await.unwrap(), [row]);
    }

    #[tokio::test]
    async fn given_a_test_result_and_a_health_report_when_stored_then_each_reads_back_whole() {
        let store = store().await;
        let result = TestResult::from_json("a".into(), 1, &object(r#"{"run_id":"r1","verdict":"fail","duration_s":1.5,"tests_total":4,"custom":"x"}"#));
        let report = HealthReport::from_json("b".into(), 2, &object(r#"{"suite":"flow","ok":true}"#));

        store.record_test_result(&result).await.unwrap();
        store.record_health_report(&report).await.unwrap();

        assert_eq!(store.test_results().await.unwrap(), [result]);
        assert_eq!(store.health_reports().await.unwrap(), [report]);
    }
}
