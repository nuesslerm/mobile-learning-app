use sea_orm::{DbErr, Schema};
use sea_orm_migration::prelude::{MigrationName, MigrationTrait, SchemaManager, Table};

use crate::infrastructure::entities as e;

/// What the spans of a job say: its use cases and how long its screens took to show.
pub struct M0010Traces;

impl MigrationName for M0010Traces {
    fn name(&self) -> &str {
        "m0010_traces"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for M0010Traces {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let schema = Schema::new(manager.get_database_backend());
        manager.create_table(schema.create_table_from_entity(e::ci_use_case::Entity).if_not_exists().to_owned()).await?;
        manager.create_table(schema.create_table_from_entity(e::ci_screen::Entity).if_not_exists().to_owned()).await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager.drop_table(Table::drop().table(e::ci_screen::Entity).if_exists().to_owned()).await?;
        manager.drop_table(Table::drop().table(e::ci_use_case::Entity).if_exists().to_owned()).await
    }
}
