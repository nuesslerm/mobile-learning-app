//! The dashboard's and the CI comment's readers over the `CI_*` tables: SQL shaped for one consumer each, answering rows keyed by the column aliases.
use sea_orm::{ConnectionTrait, DatabaseBackend, DbErr, QueryResult, Statement};
use sea_orm::sqlx::sqlite::SqliteRow;
use sea_orm::sqlx::{Column, Row, TypeInfo, ValueRef};
use serde_json::{Map, Value};

use super::repo::SqliteCiStore;
use crate::application::ports::StoreError;
use crate::application::ports_insight::{CiDashboard, CiInsightReader};
use crate::application::store::CiStore;

fn backend(e: DbErr) -> StoreError {
    StoreError::Backend(e.to_string())
}

fn failed(e: impl std::fmt::Display) -> StoreError {
    StoreError::Backend(e.to_string())
}

fn quoted(values: &[String]) -> String {
    values.iter().map(|v| format!("'{}'", v.replace('\'', "''"))).collect::<Vec<_>>().join(", ")
}

/// A column's value as JSON by the type SQLite gave this row's value, so an aggregate comes back as the number it is.
fn row_json(row: &SqliteRow) -> Result<Value, StoreError> {
    let mut out = Map::new();
    for (i, column) in row.columns().iter().enumerate() {
        let raw = row.try_get_raw(i).map_err(failed)?;
        let value = if raw.is_null() {
            Value::Null
        } else {
            match raw.type_info().name() {
                "INTEGER" => Value::from(row.try_get::<i64, _>(i).map_err(failed)?),
                "REAL" => Value::from(row.try_get::<f64, _>(i).map_err(failed)?),
                "BLOB" => Value::from(row.try_get::<Vec<u8>, _>(i).map_err(failed)?.iter().map(|b| format!("{b:02x}")).collect::<String>()),
                _ => Value::from(row.try_get::<String, _>(i).map_err(failed)?),
            }
        };
        out.insert(column.name().to_string(), value);
    }
    Ok(Value::Object(out))
}

fn as_json(rows: &[QueryResult]) -> Result<Vec<Value>, StoreError> {
    rows.iter().map(|r| row_json(r.try_as_sqlite_row().ok_or_else(|| StoreError::Backend("not a SQLite row".into()))?)).collect()
}

impl SqliteCiStore {
    pub(super) async fn rows(&self, sql: &str) -> Result<Vec<Value>, StoreError> {
        as_json(&self.db.query_all_raw(Statement::from_string(DatabaseBackend::Sqlite, sql)).await.map_err(backend)?)
    }
}

const DASHBOARD_RUNS: &str = "
    WITH recent AS (
        SELECT RUN_ID, WALL_S, RUNNER_S, QUEUE_S_TOTAL, PEAK_JOBS, AVG_JOBS, JOBS,
               CRITICAL_PATH_JOB, CRITICAL_PATH_S, PARALLEL_EFFICIENCY,
               CASE WORKFLOW
                 WHEN 'mobile_build+publish+release-testing' THEN 'mobile-build'
                 WHEN 'mobile_core+lint+pre-release-testing' THEN 'mobile-core'
                 WHEN 'backend_core+lint+pre-release-testing' THEN 'backend-core'
                 WHEN 'backend_build+deploy+release-testing' THEN 'backend-build'
                 WHEN 'cli_core+lint+pre-release-testing' THEN 'cli-core'
                 WHEN 'cli_build+publish+release-testing' THEN 'cli-build'
               END AS workflow
        FROM CI_RUN
        WHERE RUN_ID <> '' AND RUN_ID NOT GLOB '*[^0-9]*'
        ORDER BY CAST(RUN_ID AS INTEGER) DESC LIMIT 300
    ), cache AS (
        SELECT e.RUN_ID,
               SUM(CASE WHEN e.PHASE = 'restore' AND e.OUTCOME = 'ok' THEN 1 ELSE 0 END) AS hits,
               SUM(CASE WHEN e.PHASE = 'restore' AND e.OUTCOME IN ('ok', 'miss', 'timeout', 'error') THEN 1 ELSE 0 END) AS attempts,
               SUM(CASE WHEN e.PHASE = 'save' AND e.OUTCOME = 'ok' THEN 1 ELSE 0 END) AS puts,
               SUM(CASE WHEN e.OUTCOME IN ('error', 'timeout') THEN 1 ELSE 0 END) AS errors,
               AVG(CASE WHEN e.PHASE = 'restore' AND e.DURATION_MS > 0 THEN e.DURATION_MS END) AS getAvgMs,
               AVG(CASE WHEN e.PHASE = 'save' AND e.DURATION_MS > 0 THEN e.DURATION_MS END) AS putAvgMs
        FROM recent JOIN CI_CACHE_EVENT e USING (RUN_ID)
        GROUP BY e.RUN_ID
    ), nx AS (
        SELECT n.RUN_ID,
               SUM(CASE WHEN n.OUTCOME = 'hit' THEN 1 ELSE 0 END) AS nxHits,
               SUM(CASE WHEN n.OUTCOME = 'ran' THEN 1 ELSE 0 END) AS nxMisses,
               COUNT(*) AS nxTotal
        FROM recent JOIN CI_TASK n USING (RUN_ID)
        GROUP BY n.RUN_ID
    ), jobs AS (
        SELECT j.RUN_ID,
               SUM(CASE WHEN j.CONCLUSION = 'success' THEN 1 ELSE 0 END) AS jobsPassed,
               SUM(CASE WHEN j.CONCLUSION IN ('failure', 'timed_out') THEN 1 ELSE 0 END) AS jobsFailed
        FROM recent JOIN CI_JOB j USING (RUN_ID)
        WHERE j.SHA <> ''
        GROUP BY j.RUN_ID
    ), dates AS (
        SELECT j.RUN_ID, MIN(j.STARTED) AS started
        FROM recent JOIN CI_JOB j USING (RUN_ID)
        WHERE j.STARTED > 0 GROUP BY j.RUN_ID
    )
    SELECT RUN_ID AS runId, workflow, strftime('%Y-%m-%dT%H:%M:%fZ', started, 'unixepoch') AS recordedAt,
           WALL_S AS wallSeconds, RUNNER_S AS runnerSeconds,
           QUEUE_S_TOTAL AS queueSeconds, PEAK_JOBS AS peakJobs,
           AVG_JOBS AS avgJobs, JOBS AS jobsCount,
           CRITICAL_PATH_JOB AS criticalPathJob, CRITICAL_PATH_S AS criticalPathSeconds,
           PARALLEL_EFFICIENCY AS parallelEfficiency,
           cache.hits AS cacheHits, cache.attempts AS cacheAttempts,
           cache.puts AS cachePuts, cache.errors AS cacheErrors,
           cache.getAvgMs AS cacheGetAvgMs, cache.putAvgMs AS cachePutAvgMs,
           nx.nxHits AS nxHits, nx.nxMisses AS nxMisses, nx.nxTotal AS nxTotal,
           jobs.jobsPassed AS jobsPassed, jobs.jobsFailed AS jobsFailed
    FROM recent
    LEFT JOIN cache USING (RUN_ID)
    LEFT JOIN nx USING (RUN_ID)
    LEFT JOIN jobs USING (RUN_ID)
    LEFT JOIN dates USING (RUN_ID)
    ORDER BY CAST(RUN_ID AS INTEGER) DESC";

const DASHBOARD_JOBS: &str = "
    WITH latest_runs AS (
        SELECT DISTINCT RUN_ID FROM CI_JOB
        WHERE RUN_ID <> '' AND RUN_ID NOT GLOB '*[^0-9]*'
        ORDER BY CAST(RUN_ID AS INTEGER) DESC LIMIT 25
    ), job_cache AS (
        SELECT RUN_ID, JOB,
               SUM(CASE WHEN PHASE = 'restore' AND OUTCOME = 'ok' THEN 1 ELSE 0 END) AS hits,
               SUM(CASE WHEN PHASE = 'restore' AND OUTCOME IN ('ok', 'miss', 'timeout', 'error') THEN 1 ELSE 0 END) AS attempts
        FROM latest_runs JOIN CI_CACHE_EVENT USING (RUN_ID)
        GROUP BY RUN_ID, JOB
    ), job_nx AS (
        SELECT RUN_ID, COALESCE(NULLIF(GH_JOB, ''), JOB) AS JOB,
               SUM(CASE WHEN OUTCOME = 'hit' THEN 1 ELSE 0 END) AS hits,
               COUNT(*) AS total
        FROM latest_runs JOIN CI_TASK USING (RUN_ID)
        GROUP BY RUN_ID, COALESCE(NULLIF(GH_JOB, ''), JOB)
    ), slow_step AS (
        SELECT RUN_ID, JOB, STEP, DURATION_S,
               ROW_NUMBER() OVER (PARTITION BY RUN_ID, JOB ORDER BY DURATION_S DESC) AS rank
        FROM latest_runs JOIN CI_STEP USING (RUN_ID)
        WHERE DURATION_S >= 5
    )
    SELECT j.RUN_ID AS runId, j.JOB AS job, j.CONCLUSION AS conclusion,
           j.SECS AS secs, j.QUEUED_S AS queuedS,
           CASE WHEN j.CONCLUSION IN ('failure', 'timed_out') THEN j.STEP END AS failedStep,
           CASE WHEN j.CONCLUSION IN ('failure', 'timed_out') THEN substr(j.EXCERPT, 1, 400) END AS excerpt,
           j.CPU_AVG AS cpuAvg, j.CPU_MAX AS cpuMax,
           j.MEM_PEAK_MB AS memPeakMb, j.MEM_TOTAL_MB AS memTotalMb,
           j.IDLE_S AS idleS, j.SATURATED_S AS saturatedS,
           jc.hits AS cacheHits, jc.attempts AS cacheAttempts,
           jn.hits AS nxHits, jn.total AS nxTotal,
           ss.STEP AS slowestStep, ss.DURATION_S AS slowestStepS
    FROM latest_runs
    JOIN CI_JOB j USING (RUN_ID)
    LEFT JOIN job_cache jc ON jc.RUN_ID = j.RUN_ID AND jc.JOB = j.JOB
    LEFT JOIN job_nx jn ON jn.RUN_ID = j.RUN_ID AND jn.JOB = j.JOB
    LEFT JOIN slow_step ss ON ss.RUN_ID = j.RUN_ID AND ss.JOB = j.JOB AND ss.rank = 1
    WHERE j.SHA <> ''
    ORDER BY CAST(j.RUN_ID AS INTEGER) DESC, j.SECS DESC";

const DASHBOARD_CACHE_LAYERS: &str = "
    WITH latest_runs AS (
        SELECT DISTINCT RUN_ID FROM CI_CACHE_EVENT
        WHERE RUN_ID <> '' AND RUN_ID NOT GLOB '*[^0-9]*'
        ORDER BY CAST(RUN_ID AS INTEGER) DESC LIMIT 25
    )
    SELECT e.RUN_ID AS runId, e.LAYER AS layer,
           SUM(CASE WHEN e.PHASE = 'restore' AND e.OUTCOME = 'ok' THEN 1 ELSE 0 END) AS hits,
           SUM(CASE WHEN e.PHASE = 'restore' AND e.OUTCOME = 'miss' THEN 1 ELSE 0 END) AS misses,
           SUM(CASE WHEN e.PHASE = 'save' AND e.OUTCOME = 'ok' THEN 1 ELSE 0 END) AS puts,
           SUM(CASE WHEN e.OUTCOME IN ('error', 'timeout') THEN 1 ELSE 0 END) AS errors,
           AVG(CASE WHEN e.PHASE = 'restore' AND e.DURATION_MS > 0 THEN e.DURATION_MS END) AS avgGetMs,
           MAX(CASE WHEN e.PHASE = 'restore' THEN e.DURATION_MS END) AS maxGetMs,
           AVG(CASE WHEN e.PHASE = 'save' AND e.DURATION_MS > 0 THEN e.DURATION_MS END) AS avgPutMs,
           COALESCE(SUM(e.SIZE_BYTES), 0) AS bytes
    FROM latest_runs JOIN CI_CACHE_EVENT e USING (RUN_ID)
    GROUP BY e.RUN_ID, e.LAYER
    ORDER BY CAST(e.RUN_ID AS INTEGER) DESC, (hits + misses + puts) DESC";

const DASHBOARD_NX_MISSES: &str = "
    WITH latest_runs AS (
        SELECT DISTINCT RUN_ID FROM CI_TASK
        WHERE RUN_ID <> '' AND RUN_ID NOT GLOB '*[^0-9]*'
        ORDER BY CAST(RUN_ID AS INTEGER) DESC LIMIT 25
    )
    SELECT n.RUN_ID AS runId,
           COALESCE(NULLIF(n.GH_JOB, ''), n.JOB) AS job,
           COALESCE(n.MISS_REASON, 'unknown') AS reason,
           COUNT(*) AS count
    FROM latest_runs JOIN CI_TASK n USING (RUN_ID)
    WHERE n.OUTCOME = 'ran'
    GROUP BY n.RUN_ID, COALESCE(NULLIF(n.GH_JOB, ''), n.JOB), COALESCE(n.MISS_REASON, 'unknown')
    ORDER BY CAST(n.RUN_ID AS INTEGER) DESC, count DESC";

const DASHBOARD_SLOW_STEPS: &str = "
    WITH latest_runs AS (
        SELECT DISTINCT RUN_ID FROM CI_STEP
        WHERE RUN_ID <> '' AND RUN_ID NOT GLOB '*[^0-9]*'
        ORDER BY CAST(RUN_ID AS INTEGER) DESC LIMIT 25
    ), ranked AS (
        SELECT s.RUN_ID AS runId, s.JOB AS job, s.STEP AS step, s.DURATION_S AS durationS, s.CONCLUSION AS conclusion,
               ROW_NUMBER() OVER (PARTITION BY s.RUN_ID ORDER BY s.DURATION_S DESC) AS rank
        FROM latest_runs JOIN CI_STEP s USING (RUN_ID)
        WHERE s.DURATION_S >= 1
    )
    SELECT runId, job, step, durationS, conclusion
    FROM ranked WHERE rank <= 60
    ORDER BY CAST(runId AS INTEGER) DESC, durationS DESC";

const DASHBOARD_COMMANDS: &str = "
    WITH latest_runs AS (
        SELECT DISTINCT RUN_ID FROM CI_COMMAND
        WHERE RUN_ID <> '' AND RUN_ID NOT GLOB '*[^0-9]*'
        ORDER BY CAST(RUN_ID AS INTEGER) DESC LIMIT 25
    )
    SELECT c.RUN_ID AS runId, c.JOB AS job, c.STEP_NO AS stepNo, c.SEQ AS seq,
           c.PARENT_STEP AS parentStep, c.COMMAND AS command,
           c.CATEGORY AS category, c.SUBCATEGORY AS subcategory,
           c.SOURCE AS source, c.DURATION_MS AS durationMs, c.OUTCOME AS outcome
    FROM latest_runs JOIN CI_COMMAND c USING (RUN_ID)
    WHERE c.DURATION_MS >= 100
    ORDER BY CAST(c.RUN_ID AS INTEGER) DESC, c.DURATION_MS DESC
    LIMIT 2500";

const DASHBOARD_CI_TASK: &str = "
    WITH latest_runs AS (
        SELECT DISTINCT RUN_ID FROM CI_TASK
        WHERE RUN_ID <> '' AND RUN_ID NOT GLOB '*[^0-9]*'
        ORDER BY CAST(RUN_ID AS INTEGER) DESC LIMIT 25
    ), ranked AS (
        SELECT n.RUN_ID AS runId,
               COALESCE(NULLIF(n.GH_JOB, ''), n.JOB) AS job,
               n.TASK AS task,
               n.OUTCOME AS outcome,
               n.MS AS ms,
               n.PASSED != 0 AS passed,
               n.MISS_REASON AS missReason,
               ROW_NUMBER() OVER (PARTITION BY n.RUN_ID ORDER BY n.PASSED ASC, n.MS DESC) AS rank
        FROM latest_runs JOIN CI_TASK n USING (RUN_ID)
    )
    SELECT runId, job, task, outcome, ms, passed, missReason
    FROM ranked WHERE rank <= 60
    ORDER BY CAST(runId AS INTEGER) DESC, passed ASC, ms DESC";

const DASHBOARD_TESTS: &str = "
    WITH latest_runs AS (
        SELECT DISTINCT RUN_ID FROM TEST_RESULTS
        WHERE RUN_ID <> '' AND RUN_ID NOT GLOB '*[^0-9]*'
        ORDER BY CAST(RUN_ID AS INTEGER) DESC LIMIT 25
    )
    SELECT t.RUN_ID AS runId, t.HARNESS AS harness, t.PLATFORM AS platform,
           COUNT(*) AS units,
           SUM(CASE WHEN lower(COALESCE(t.VERDICT,'')) IN ('fail','failed','error') THEN 1 ELSE 0 END) AS failedUnits,
           SUM(COALESCE(t.TESTS_TOTAL, 0)) AS testsTotal,
           SUM(COALESCE(t.TESTS_FAILED, 0)) AS testsFailed,
           SUM(COALESCE(t.WARNINGS, 0)) AS warnings,
           SUM(COALESCE(t.DURATION_S, 0)) AS durationS
    FROM latest_runs JOIN TEST_RESULTS t USING (RUN_ID)
    GROUP BY t.RUN_ID, t.HARNESS, t.PLATFORM
    ORDER BY CAST(t.RUN_ID AS INTEGER) DESC, t.HARNESS, t.PLATFORM";

const DASHBOARD_SUGGESTIONS: &str = "SELECT RUN_ID AS runId, BASELINE_RUN_ID AS baselineRunId, SUGGESTION AS text
    FROM CI_RUN WHERE SUGGESTION IS NOT NULL AND RUN_ID <> '' AND RUN_ID NOT GLOB '*[^0-9]*'
      AND BASELINE_RUN_ID <> '' AND BASELINE_RUN_ID NOT GLOB '*[^0-9]*'
    ORDER BY CAST(RUN_ID AS INTEGER) DESC LIMIT 12";

const RUN_EVIDENCE: &str = "
    SELECT RUN_ID AS runId, WORKFLOW AS workflow, WALL_S AS wallSeconds,
           RUNNER_S AS runnerSeconds, QUEUE_S_TOTAL AS queueSeconds
    FROM CI_RUN
    WHERE RUN_ID <> '' AND RUN_ID NOT GLOB '*[^0-9]*'
    ORDER BY CAST(RUN_ID AS INTEGER) DESC LIMIT 300";

/// A successful run: no job failed, was cancelled or has no conclusion. The table keeps no branch, and only dev's pipeline merges its rows.
const SUCCESSFUL_RUNS: &str = "SELECT p.RUN_ID AS run, p.WORKFLOW AS workflow, p.WALL_S AS wall, p.CRITICAL_PATH_S AS critical, p.QUEUE_S_TOTAL AS queue, MIN(j.TS) AS ts \
    FROM CI_RUN p JOIN CI_JOB j ON j.RUN_ID = p.RUN_ID AND j.SHA <> '' WHERE p.WORKFLOW LIKE '%+%' GROUP BY p.RUN_ID \
    HAVING SUM(CASE WHEN j.CONCLUSION IS NULL OR j.CONCLUSION IN ('failure', 'cancelled') THEN 1 ELSE 0 END) = 0 ORDER BY ts DESC, p.RUN_ID DESC LIMIT 2000";

#[async_trait::async_trait]
impl CiStore for SqliteCiStore {
    async fn close(self: Box<Self>) -> Result<(), StoreError> {
        SqliteCiStore::close(*self).await
    }
}

#[async_trait::async_trait]
impl CiInsightReader for SqliteCiStore {
    async fn dashboard(&self) -> Result<CiDashboard, StoreError> {
        Ok(CiDashboard {
            runs: self.rows(DASHBOARD_RUNS).await?,
            jobs: self.rows(DASHBOARD_JOBS).await?,
            cache_layers: self.rows(DASHBOARD_CACHE_LAYERS).await?,
            nx_misses: self.rows(DASHBOARD_NX_MISSES).await?,
            slow_steps: self.rows(DASHBOARD_SLOW_STEPS).await?,
            commands: self.rows(DASHBOARD_COMMANDS).await?,
            nx_tasks: self.rows(DASHBOARD_CI_TASK).await?,
            tests: self.rows(DASHBOARD_TESTS).await?,
            suggestions: self.rows(DASHBOARD_SUGGESTIONS).await?,
        })
    }

    async fn run_evidence(&self) -> Result<Vec<Value>, StoreError> {
        self.rows(RUN_EVIDENCE).await
    }

    async fn run_has_suggestion(&self, run_id: &str) -> Result<bool, StoreError> {
        let rows = self.rows(&format!("SELECT 1 AS found FROM CI_RUN WHERE RUN_ID = '{}' AND SUGGESTION IS NOT NULL", run_id.replace('\'', "''"))).await?;
        Ok(!rows.is_empty())
    }

    async fn successful_runs(&self) -> Result<Vec<Value>, StoreError> {
        self.rows(SUCCESSFUL_RUNS).await
    }

    async fn job_seconds(&self, run_ids: &[String]) -> Result<Vec<Value>, StoreError> {
        self.rows(&format!("SELECT RUN_ID AS run, JOB AS job, SECS AS secs FROM CI_JOB WHERE RUN_ID IN ({}) AND SECS > 0 AND COALESCE(CONCLUSION, '') <> 'skipped'", quoted(run_ids))).await
    }

    async fn run_workflows(&self) -> Result<Vec<Value>, StoreError> {
        self.rows("SELECT p.RUN_ID AS run, p.WORKFLOW AS workflow, MIN(j.TS) AS ts, MIN(j.SHA) AS sha FROM CI_RUN p JOIN CI_JOB j ON j.RUN_ID = p.RUN_ID AND j.SHA <> '' GROUP BY p.RUN_ID").await
    }

    async fn run_profile(&self, run_id: &str) -> Result<Vec<Value>, StoreError> {
        self.rows(&format!(
            "SELECT WORKFLOW AS workflow, WALL_S AS wall, RUNNER_S AS runner, PEAK_JOBS AS peak, AVG_JOBS AS avg, QUEUE_S_TOTAL AS queue, QUEUE_S_MAX AS queue_max, JOBS AS jobs, \
             CRITICAL_PATH_JOB AS path, CRITICAL_PATH_S AS path_s, PARALLEL_EFFICIENCY AS efficiency FROM CI_RUN WHERE RUN_ID IN ({})",
            quoted(&[run_id.to_string()])
        ))
        .await
    }

    async fn job_resources(&self, run_id: &str) -> Result<Vec<Value>, StoreError> {
        self.rows(&format!(
            "SELECT JOB AS job, COALESCE(WORKFLOW, '') AS workflow, COALESCE(RUNNER, '') AS runner, CORES AS cores, SAMPLES AS samples, CPU_AVG AS cpu_avg, CPU_P95 AS cpu_p95, CPU_MAX AS cpu_max, \
             IOWAIT_AVG AS iowait, MEM_AVG_MB AS mem_avg, MEM_PEAK_MB AS mem_peak, MEM_TOTAL_MB AS mem_total, SWAP_PEAK_MB AS swap, LOAD1_MAX AS load1, PSI_CPU_MAX AS psi_cpu, \
             PSI_MEM_MAX AS psi_mem, PSI_IO_MAX AS psi_io, READ_MB AS read_mb, WRITE_MB AS write_mb, DURATION_S AS duration, IDLE_S AS idle, SATURATED_S AS saturated \
             FROM CI_JOB WHERE RUN_ID IN ({}) AND SAMPLES IS NOT NULL ORDER BY JOB",
            quoted(&[run_id.to_string()])
        ))
        .await
    }

    async fn step_timings(&self, run_id: &str) -> Result<Vec<Value>, StoreError> {
        self.rows(&format!("SELECT JOB AS job, STEP_NO AS no, STEP AS step, STARTED AS started, COMPLETED AS completed, DURATION_S AS secs, CONCLUSION AS conclusion FROM CI_STEP WHERE RUN_ID IN ({}) ORDER BY JOB, STEP_NO", quoted(&[run_id.to_string()]))).await
    }

    async fn step_resources(&self, run_id: &str) -> Result<Vec<Value>, StoreError> {
        self.rows(&format!("SELECT JOB AS job, STEP_NO AS no, STEP AS step, DURATION_S AS secs, IDLE_S AS idle, SATURATED_S AS saturated, IOWAIT_AVG AS iowait FROM CI_STEP WHERE RUN_ID IN ({}) AND IDLE_S IS NOT NULL ORDER BY JOB, STEP_NO", quoted(&[run_id.to_string()]))).await
    }

    async fn step_durations(&self, run_ids: &[String]) -> Result<Vec<Value>, StoreError> {
        self.rows(&format!("SELECT RUN_ID AS run, STEP AS step, DURATION_S AS secs FROM CI_STEP WHERE DURATION_S IS NOT NULL AND RUN_ID IN ({})", quoted(run_ids))).await
    }

    async fn ran_units(&self) -> Result<Vec<Value>, StoreError> {
        self.rows("SELECT RUN_ID AS RUN_ID, STAGE AS STAGE, UNIT AS UNIT, MS AS MS FROM CI_UNIT WHERE OUTCOME = 'ran'").await
    }

    async fn latest_unit_run(&self) -> Result<Option<String>, StoreError> {
        let rows = self.rows("SELECT RUN_ID AS RUN_ID FROM CI_UNIT ORDER BY STARTED_MS DESC LIMIT 1").await?;
        Ok(rows.first().and_then(|r| r["RUN_ID"].as_str()).map(str::to_string))
    }

    async fn job_names(&self, run_id: &str) -> Result<Vec<String>, StoreError> {
        let rows = self.rows(&format!("SELECT JOB FROM CI_JOB WHERE RUN_ID = '{}'", run_id.replace('\'', "''"))).await?;
        Ok(rows.iter().filter_map(|r| r["job"].as_str()).map(str::to_string).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::ports::{CiReport, CiWriter};
    use crate::application::ports_jobs::CiJobWriter;
    use crate::domain::records::{CiCacheEvent, CiRun};

    fn run(id: &str) -> CiRun {
        CiRun { run_id: id.into(), workflow: Some("cli_core+lint+pre-release-testing".into()), wall_s: Some(10.0), runner_s: Some(20.0), peak_jobs: Some(3), avg_jobs: Some(1.5), queue_s_total: Some(2.0), queue_s_max: Some(1.0), jobs: Some(1), critical_path_job: Some("build".into()), critical_path_s: Some(9.0), parallel_efficiency: Some(0.5), baseline_run_id: None, suggestion: None }
    }

    fn restore(run_id: &str, layer: &str, outcome: &str) -> CiCacheEvent {
        CiCacheEvent { run_id: run_id.into(), ts: 100, attempt: None, workflow: None, job: "build".into(), stage: "lint".into(), shard: "0".into(), layer: layer.into(), phase: "restore".into(), key_requested: None, key_matched: None, match_kind: "exact".into(), size_bytes: Some(10), duration_ms: Some(3), outcome: outcome.into(), reason: None, entries: None, db_rows: None, wal_bytes: None }
    }

    #[tokio::test]
    async fn given_an_empty_store_when_the_dashboard_is_read_then_every_section_is_empty() {
        let store = SqliteCiStore::connect("sqlite::memory:").await.unwrap();

        let dashboard = store.dashboard().await.unwrap();

        assert_eq!(dashboard, CiDashboard::default());
    }

    #[tokio::test]
    async fn given_a_run_with_a_suggestion_when_asked_then_only_that_run_has_one() {
        let store = SqliteCiStore::connect("sqlite::memory:").await.unwrap();
        store.write(&CiReport { run: Some(run("100")), ..CiReport::default() }).await.unwrap();
        store.set_run_suggestion("100", "90", "compare the queue").await.unwrap();

        let (with, without) = (store.run_has_suggestion("100").await.unwrap(), store.run_has_suggestion("101").await.unwrap());

        assert_eq!((with, without), (true, false));
    }

    #[tokio::test]
    async fn given_a_run_with_a_cache_hit_when_the_dashboard_is_read_then_the_layer_counts_are_numbers_under_their_aliases() {
        let store = SqliteCiStore::connect("sqlite::memory:").await.unwrap();
        store.write(&CiReport { cache_events: vec![restore("100", "pnpm", "ok")], ..CiReport::default() }).await.unwrap();

        let layers = store.dashboard().await.unwrap().cache_layers;

        assert_eq!(layers[0], serde_json::json!({ "runId": "100", "layer": "pnpm", "hits": 1, "misses": 0, "puts": 0, "errors": 0, "avgGetMs": 3.0, "maxGetMs": 3, "avgPutMs": null, "bytes": 10 }));
    }

    #[tokio::test]
    async fn given_a_stored_run_when_its_evidence_is_read_then_the_timings_come_under_the_dashboard_names() {
        let store = SqliteCiStore::connect("sqlite::memory:").await.unwrap();
        store.write(&CiReport { run: Some(run("100")), ..CiReport::default() }).await.unwrap();

        let evidence = store.run_evidence().await.unwrap();

        assert_eq!(evidence, vec![serde_json::json!({ "runId": "100", "workflow": "cli_core+lint+pre-release-testing", "wallSeconds": 10.0, "runnerSeconds": 20.0, "queueSeconds": 2.0 })]);
    }
}
