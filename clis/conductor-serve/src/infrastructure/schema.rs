use crate::domain::operation::native_sql_shapes;
use rusqlite::{Connection, OpenFlags};
use serde_json::{json, Value};
use std::path::Path;

pub fn check(database: &Path, include_inventory: bool) -> Result<Value, String> {
    let mut connection = Connection::open_with_flags(database, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|error| format!("Open fixture database: {error}"))?;
    let db = connection
        .transaction()
        .map_err(|error| error.to_string())?;
    let mut verified = Vec::new();
    for (name, sql) in native_sql_shapes() {
        db.prepare(&sql)
            .map_err(|error| format!("{name}: {error}"))?;
        verified.push(name);
    }
    let mut result = json!({"schema":"conductor-schema-check/1","ok":true,"queries":verified});
    if include_inventory {
        result["inventory"] =
            inventory(&db).map_err(|error| format!("Read schema inventory: {error}"))?;
    }
    Ok(result)
}

fn inventory(db: &Connection) -> rusqlite::Result<Value> {
    let mut schema =
        db.prepare("SELECT type, name, tbl_name, sql FROM sqlite_master ORDER BY type, name")?;
    let objects = schema
        .query_map([], |row| {
            let kind: String = row.get(0)?;
            let name: String = row.get(1)?;
            let table: String = row.get(2)?;
            let definition: Option<String> = row.get(3)?;
            Ok(json!({"type":kind, "name":name, "table":table, "sql":definition}))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut history =
        db.prepare("SELECT version, description, success FROM _sqlx_migrations ORDER BY version")?;
    let migrations = history
        .query_map([], |row| {
            let version: i64 = row.get(0)?;
            let description: String = row.get(1)?;
            let success: bool = row.get(2)?;
            Ok(json!({"version":version, "description":description, "success":success}))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(json!({"objects":objects, "migrations":migrations}))
}
