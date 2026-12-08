use super::state::block_on;
use crate::domain::operation::native_sql_shapes;
use serde_json::{json, Value};
use sqlx::sqlite::{SqliteConnectOptions, SqliteConnection};
use sqlx::{AssertSqlSafe, SqlSafeStr, ConnectOptions, Connection, Executor, Row};
use std::path::Path;

pub fn check(database: &Path, include_inventory: bool) -> Result<Value, String> {
    let options = SqliteConnectOptions::new().filename(database).read_only(true).disable_statement_logging();
    block_on(async {
        let mut connection = options
            .connect()
            .await
            .map_err(|error| format!("Open fixture database: {error}"))?;
        let mut db = connection.begin().await.map_err(|error| error.to_string())?;
        let mut verified = Vec::new();
        for (name, sql) in native_sql_shapes() {
            // The statements are this crate's fixed shapes, prepared only to check them against the schema.
            (&mut *db)
                .prepare(AssertSqlSafe(sql).into_sql_str())
                .await
                .map_err(|error| format!("{name}: {error}"))?;
            verified.push(name);
        }
        let mut result = json!({"schema":"conductor-schema-check/1","ok":true,"queries":verified});
        if include_inventory {
            result["inventory"] = inventory(&mut db)
                .await
                .map_err(|error| format!("Read schema inventory: {error}"))?;
        }
        Ok(result)
    })
}

async fn inventory(db: &mut SqliteConnection) -> Result<Value, sqlx::Error> {
    let objects = sqlx::query("SELECT type, name, tbl_name, sql FROM sqlite_master ORDER BY type, name")
        .fetch_all(&mut *db)
        .await?
        .iter()
        .map(|row| {
            let kind: String = row.try_get(0)?;
            let name: String = row.try_get(1)?;
            let table: String = row.try_get(2)?;
            let definition: Option<String> = row.try_get(3)?;
            Ok(json!({"type":kind, "name":name, "table":table, "sql":definition}))
        })
        .collect::<Result<Vec<_>, sqlx::Error>>()?;
    let migrations = sqlx::query("SELECT version, description, success FROM _sqlx_migrations ORDER BY version")
        .fetch_all(&mut *db)
        .await?
        .iter()
        .map(|row| {
            let version: i64 = row.try_get(0)?;
            let description: String = row.try_get(1)?;
            let success: bool = row.try_get(2)?;
            Ok(json!({"version":version, "description":description, "success":success}))
        })
        .collect::<Result<Vec<_>, sqlx::Error>>()?;
    Ok(json!({"objects":objects, "migrations":migrations}))
}
