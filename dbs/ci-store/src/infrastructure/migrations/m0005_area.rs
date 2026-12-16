use sea_orm::{ConnectionTrait, DbErr, Schema};
use sea_orm_migration::prelude::{MigrationName, MigrationTrait, SchemaManager};

use crate::infrastructure::entities as e;

/// An `area` in the key of `CI_JOB` and `CI_TASK`: one run of several areas holds a `core-tests (1/6)` of each, and a task of the same hash that ran in two of them.
pub struct M0005Area;

impl MigrationName for M0005Area {
    fn name(&self) -> &str {
        "m0005_area"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for M0005Area {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        // a database `m0001_init` made from today's entity has the column in its key already
        if manager.has_column("CI_JOB", "area").await? {
            return Ok(());
        }
        let db = manager.get_connection();
        let schema = Schema::new(db.get_database_backend());
        for (table, create) in [
            ("CI_JOB", schema.create_table_from_entity(e::ci_job::Entity).to_owned()),
            ("CI_TASK", schema.create_table_from_entity(e::ci_task::Entity).to_owned()),
        ] {
            // SQLite cannot change a key in place: the old table steps aside, the new one is made from the entity and takes its rows with `area` empty
            db.execute_unprepared(&format!("ALTER TABLE {table} RENAME TO {table}_OLD")).await?;
            manager.create_table(create).await?;
            let columns = old_columns(db, table).await?;
            let list = columns.join(", ");
            let select = columns.join(", ");
            db.execute_unprepared(&format!("INSERT INTO {table} ({list}, area) SELECT {select}, '' FROM {table}_OLD")).await?;
            db.execute_unprepared(&format!("DROP TABLE {table}_OLD")).await?;
        }
        Ok(())
    }

    async fn down(&self, _manager: &SchemaManager) -> Result<(), DbErr> {
        Ok(())
    }
}

async fn old_columns(db: &impl ConnectionTrait, table: &str) -> Result<Vec<String>, DbErr> {
    let rows = db.query_all_raw(sea_orm::Statement::from_string(db.get_database_backend(), format!("PRAGMA table_info({table}_OLD)"))).await?;
    rows.iter().map(|r| r.try_get::<String>("", "name")).collect()
}

#[cfg(test)]
mod tests {
    use sea_orm::{ConnectionTrait, Database, DatabaseBackend, Schema, Statement};

    use super::*;

    async fn old_job_table(db: &sea_orm::DatabaseConnection) {
        let create = Schema::new(DatabaseBackend::Sqlite).create_table_from_entity(e::ci_job::Entity);
        let sql = DatabaseBackend::Sqlite.build(&create).to_string();
        let old = sql.replace("\"area\" varchar NOT NULL DEFAULT '',", "").replace("\"run_id\", \"area\", \"job\"", "\"run_id\", \"job\"");
        assert!(!old.contains("area"), "{old}");
        db.execute_unprepared(&old).await.unwrap();
    }

    #[tokio::test]
    async fn given_a_job_table_keyed_without_area_when_migrated_then_rows_keep_an_empty_area_and_the_key_takes_two_areas() {
        let path = std::env::temp_dir().join(format!("ci-store-m0005-{}.sqlite", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let db = Database::connect(format!("sqlite://{}?mode=rwc", path.display())).await.unwrap();
        old_job_table(&db).await;
        db.execute_unprepared("INSERT INTO CI_JOB (run_id, job, sha, ts, kind, secs, queued) VALUES ('7', 'core-tests (1/6)', 'abc', 1, 'core-tests', 2, 0)").await.unwrap();
        let task = Schema::new(DatabaseBackend::Sqlite).create_table_from_entity(e::ci_task::Entity);
        let old_task = DatabaseBackend::Sqlite.build(&task).to_string().replace("\"area\" varchar NOT NULL DEFAULT '',", "").replace(", \"area\"", "");
        db.execute_unprepared(&old_task).await.unwrap();

        M0005Area.up(&SchemaManager::new(&db)).await.unwrap();

        db.execute_unprepared("INSERT INTO CI_JOB (run_id, job, area, sha, ts, kind, secs, queued) VALUES ('7', 'core-tests (1/6)', 'cli_core', 'abc', 1, 'core-tests', 3, 0)").await.unwrap();
        let rows = db.query_all_raw(Statement::from_string(DatabaseBackend::Sqlite, "SELECT area FROM CI_JOB ORDER BY area".to_string())).await.unwrap();
        let areas: Vec<String> = rows.iter().map(|r| r.try_get("", "area").unwrap()).collect();
        assert_eq!(areas, vec!["".to_string(), "cli_core".to_string()]);
        let _ = std::fs::remove_file(&path);
    }
}
