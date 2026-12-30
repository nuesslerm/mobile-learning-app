use sea_orm::{DbErr, Schema};
use sea_orm_migration::prelude::{MigrationName, MigrationTrait, SchemaManager, Table};

use crate::infrastructure::entities as e;

/// What a run planned: its settings, its jobs and every target with the decision about it.
pub struct M0008Plan;

impl MigrationName for M0008Plan {
    fn name(&self) -> &str {
        "m0008_plan"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for M0008Plan {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let schema = Schema::new(manager.get_database_backend());
        manager.create_table(schema.create_table_from_entity(e::ci_plan::Entity).if_not_exists().to_owned()).await?;
        manager.create_table(schema.create_table_from_entity(e::ci_plan_job::Entity).if_not_exists().to_owned()).await?;
        manager.create_table(schema.create_table_from_entity(e::ci_plan_target::Entity).if_not_exists().to_owned()).await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager.drop_table(Table::drop().table(e::ci_plan_target::Entity).if_exists().to_owned()).await?;
        manager.drop_table(Table::drop().table(e::ci_plan_job::Entity).if_exists().to_owned()).await?;
        manager.drop_table(Table::drop().table(e::ci_plan::Entity).if_exists().to_owned()).await
    }
}
