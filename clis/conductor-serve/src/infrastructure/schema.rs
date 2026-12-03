use crate::domain::operation::native_sql_shapes;
use rusqlite::{Connection, OpenFlags};
use std::path::Path;

pub fn check(database: &Path) -> Result<Vec<&'static str>, String> {
    let db = Connection::open_with_flags(database, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|error| format!("Open fixture database: {error}"))?;
    let mut verified = Vec::new();
    for (name, sql) in native_sql_shapes() {
        db.prepare(&sql).map_err(|error| format!("{name}: {error}"))?;
        verified.push(name);
    }
    Ok(verified)
}
