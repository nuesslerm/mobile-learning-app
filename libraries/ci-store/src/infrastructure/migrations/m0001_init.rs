use sea_orm::{ConnectionTrait, DbErr, Schema};
use sea_orm_migration::prelude::{MigrationName, MigrationTrait, SchemaManager, Table};

use crate::infrastructure::entities as e;

/// Every table of this store, created from its entity; the tables of the layout it replaces are dropped first.
pub struct M0001Init;

impl MigrationName for M0001Init {
    fn name(&self) -> &str {
        "m0001_init"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for M0001Init {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        for old in OLD_TABLES {
            db.execute_unprepared(&format!("DROP TABLE IF EXISTS {old}")).await?;
        }
        let schema = Schema::new(db.get_database_backend());
        manager.create_table(schema.create_table_from_entity(e::ci_run::Entity).if_not_exists().to_owned()).await?;
        manager.create_table(schema.create_table_from_entity(e::ci_job::Entity).if_not_exists().to_owned()).await?;
        manager.create_table(schema.create_table_from_entity(e::ci_step::Entity).if_not_exists().to_owned()).await?;
        manager.create_table(schema.create_table_from_entity(e::ci_command::Entity).if_not_exists().to_owned()).await?;
        manager.create_table(schema.create_table_from_entity(e::ci_task::Entity).if_not_exists().to_owned()).await?;
        manager.create_table(schema.create_table_from_entity(e::ci_cache_event::Entity).if_not_exists().to_owned()).await?;
        manager.create_table(schema.create_table_from_entity(e::ci_unit::Entity).if_not_exists().to_owned()).await?;
        manager.create_table(schema.create_table_from_entity(e::ci_test::Entity).if_not_exists().to_owned()).await?;
        manager.create_table(schema.create_table_from_entity(e::ci_concurrency::Entity).if_not_exists().to_owned()).await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager.drop_table(Table::drop().table(e::ci_concurrency::Entity).if_exists().to_owned()).await?;
        manager.drop_table(Table::drop().table(e::ci_test::Entity).if_exists().to_owned()).await?;
        manager.drop_table(Table::drop().table(e::ci_unit::Entity).if_exists().to_owned()).await?;
        manager.drop_table(Table::drop().table(e::ci_cache_event::Entity).if_exists().to_owned()).await?;
        manager.drop_table(Table::drop().table(e::ci_task::Entity).if_exists().to_owned()).await?;
        manager.drop_table(Table::drop().table(e::ci_command::Entity).if_exists().to_owned()).await?;
        manager.drop_table(Table::drop().table(e::ci_step::Entity).if_exists().to_owned()).await?;
        manager.drop_table(Table::drop().table(e::ci_job::Entity).if_exists().to_owned()).await?;
        manager.drop_table(Table::drop().table(e::ci_run::Entity).if_exists().to_owned()).await?;
        Ok(())
    }
}

const OLD_TABLES: &[&str] = &[
    "NX_TASKS",
    "CI_METRICS",
    "CI_JOBS",
    "CI_JOB_RESOURCES",
    "CI_TASK_RESOURCES",
    "CI_STEPS",
    "CI_STEP_RESOURCES",
    "CI_RUN_PROFILE",
    "CI_DASHBOARD_SUGGESTIONS",
    "CI_UNITS",
    "CI_TESTS",
    "CI_CONCURRENCY",
    "CI_COMMANDS",
    "CI_CACHE_EVENTS",
    "CI_TASKS",
];
