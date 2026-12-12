use sea_orm::{ConnectionTrait, DbErr, Schema};
use sea_orm_migration::prelude::{MigrationName, MigrationTrait, SchemaManager, Table};

use crate::infrastructure::entities as e;

/// The tables of the layout this store replaced, which a database made before it may still hold.
const LEGACY: [&str; 13] = [
    "NX_TASKS", "CI_METRICS", "CI_JOBS", "CI_JOB_RESOURCES", "CI_TASK_RESOURCES", "CI_STEPS", "CI_STEP_RESOURCES", "CI_RUN_PROFILE", "CI_DASHBOARD_SUGGESTIONS", "CI_UNITS", "CI_TESTS", "CI_COMMANDS",
    "CI_CACHE_EVENTS",
];

/// Makes `CI_METRIC`, the typed successor of `CI_METRICS`, then drops every legacy table; the rows they held are not carried over.
pub struct M0003DropLegacy;

impl MigrationName for M0003DropLegacy {
    fn name(&self) -> &str {
        "m0003_drop_legacy"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for M0003DropLegacy {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        let schema = Schema::new(db.get_database_backend());
        manager.create_table(schema.create_table_from_entity(e::ci_metric::Entity).if_not_exists().to_owned()).await?;
        for table in LEGACY {
            db.execute_unprepared(&format!("DROP TABLE IF EXISTS {table}")).await?;
        }
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager.drop_table(Table::drop().table(e::ci_metric::Entity).if_exists().to_owned()).await
    }
}
