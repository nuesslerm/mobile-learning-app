//! The CI comment's and the planner's readers over the `CI_*` tables: SQL shaped for one consumer each, answering rows keyed by the column aliases.
use sea_orm::{ConnectionTrait, DatabaseBackend, DbErr, QueryResult, Statement};
use sea_orm::sqlx::sqlite::SqliteRow;
use sea_orm::sqlx::{Column, Row, TypeInfo, ValueRef};
use serde_json::{Map, Value};

use super::repo::SqliteCiStore;
use crate::application::ports::StoreError;
use crate::application::ports_insight::CiInsightReader;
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
