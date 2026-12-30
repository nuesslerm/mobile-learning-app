//! Raw SQL over one sqlx connection, for what no store port covers: `wf ci db query` runs the caller's SQL by table name, the merge copies whatever tables
//! a job database holds, the seal compacts the file (`VACUUM`), and the build engine's own databases belong to another tool; each CI database site is marked `raw-sql`.
//! Synchronous like `ledger_store`: the connection owns a current-thread runtime.
use serde_json::{Map, Value};
use sqlx::sqlite::{SqliteConnectOptions, SqliteConnection};
use sqlx::{AssertSqlSafe, Column, ConnectOptions, Connection as _, Row, TypeInfo, ValueRef};
use std::cell::RefCell;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Runs one operation of the database in its span.
fn traced<T>(runtime: &tokio::runtime::Runtime, operation: &str, work: impl Future<Output = Result<T, sqlx::Error>>) -> Result<T, sqlx::Error> {
    let span = tracing::info_span!("db", otel.name = %format!("db.ci.{operation}"), otel.kind = "client", db.store = "ci", db.operation = operation, otel.status_code = tracing::field::Empty).entered();
    let result = runtime.block_on(work);
    if result.is_err() {
        span.record("otel.status_code", "ERROR");
    }
    result
}

fn failed(e: impl std::fmt::Display) -> String {
    format!("ci database: {e}")
}

pub struct Connection {
    runtime: tokio::runtime::Runtime,
    conn: RefCell<Option<SqliteConnection>>,
    path: PathBuf,
}

impl Connection {
    /// Opens the file at `path`, made when absent. The rollback journal keeps it one self-contained file.
    pub fn open(path: &Path) -> Result<Connection, String> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        Self::with(path, SqliteConnectOptions::new().filename(path).create_if_missing(true))
    }

    /// Opens a file that must exist and leaves it unchanged.
    pub fn open_read_only(path: &Path) -> Result<Connection, String> {
        Self::with(path, SqliteConnectOptions::new().filename(path).read_only(true))
    }

    /// Opens a file that must exist, for writing.
    pub fn open_existing(path: &Path) -> Result<Connection, String> {
        Self::with(path, SqliteConnectOptions::new().filename(path))
    }

    fn with(path: &Path, options: SqliteConnectOptions) -> Result<Connection, String> {
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(failed)?;
        let options = options.busy_timeout(Duration::from_secs(10)).foreign_keys(false).disable_statement_logging();
        let conn = traced(&runtime, "open", options.connect()).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(Connection { runtime, conn: RefCell::new(Some(conn)), path: path.to_path_buf() })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Runs several statements that take no parameters.
    pub fn execute_batch(&self, sql: &str) -> Result<(), String> {
        let mut conn = self.conn.borrow_mut();
        let conn = conn.as_mut().ok_or("ci database: closed")?;
        traced(&self.runtime, "execute", sqlx::raw_sql(AssertSqlSafe(sql.to_string())).execute(&mut *conn)).map(|_| ()).map_err(failed)
    }

    /// Runs one statement with `?1`, `?2`... bound to `params`; the rows it changed come back.
    pub fn execute(&self, sql: &str, params: &[Value]) -> Result<u64, String> {
        let mut conn = self.conn.borrow_mut();
        let conn = conn.as_mut().ok_or("ci database: closed")?;
        let query = params.iter().fold(sqlx::query(AssertSqlSafe(sql.to_string())), |q, p| bind(q, p));
        traced(&self.runtime, "execute", query.execute(&mut *conn)).map(|r| r.rows_affected()).map_err(failed)
    }

    /// Rows of a query as JSON objects, column name to value.
    pub fn query(&self, sql: &str) -> Result<Vec<Value>, String> {
        self.query_with(sql, &[])
    }

    pub fn query_with(&self, sql: &str, params: &[Value]) -> Result<Vec<Value>, String> {
        let mut conn = self.conn.borrow_mut();
        let conn = conn.as_mut().ok_or("ci database: closed")?;
        let query = params.iter().fold(sqlx::query(AssertSqlSafe(sql.to_string())), |q, p| bind(q, p));
        let rows = traced(&self.runtime, "query", query.fetch_all(&mut *conn)).map_err(failed)?;
        rows.iter().map(row_json).collect()
    }

    /// The first column of the first row, `Null` when the query returns none.
    pub fn scalar(&self, sql: &str, params: &[Value]) -> Result<Value, String> {
        let rows = self.query_with(sql, params)?;
        Ok(rows.first().and_then(|r| r.as_object()).and_then(|o| o.values().next()).cloned().unwrap_or(Value::Null))
    }
}

impl Drop for Connection {
    fn drop(&mut self) {
        if let Some(conn) = self.conn.get_mut().take() {
            let _ = self.runtime.block_on(conn.close());
        }
    }
}

type Query<'q> = sqlx::query::Query<'q, sqlx::Sqlite, sqlx::sqlite::SqliteArguments>;

fn bind<'q>(q: Query<'q>, value: &Value) -> Query<'q> {
    match value {
        Value::Null => q.bind(None::<i64>),
        Value::Bool(b) => q.bind(i64::from(*b)),
        Value::Number(n) => match n.as_i64() {
            Some(i) => q.bind(i),
            None => q.bind(n.as_f64().unwrap_or(0.0)),
        },
        Value::String(s) => q.bind(s.clone()),
        other => q.bind(other.to_string()),
    }
}

fn row_json(row: &sqlx::sqlite::SqliteRow) -> Result<Value, String> {
    let mut out = Map::new();
    for (i, column) in row.columns().iter().enumerate() {
        let raw = row.try_get_raw(i).map_err(failed)?;
        let value = if raw.is_null() {
            Value::Null
        } else {
            match raw.type_info().name() {
                "INTEGER" => Value::from(row.try_get::<i64, _>(i).map_err(failed)?),
                "REAL" => Value::from(row.try_get::<f64, _>(i).map_err(failed)?),
                "BLOB" => Value::from(hex::encode(row.try_get::<Vec<u8>, _>(i).map_err(failed)?)),
                _ => Value::from(row.try_get::<String, _>(i).map_err(failed)?),
            }
        };
        out.insert(column.name().to_string(), value);
    }
    Ok(Value::Object(out))
}
