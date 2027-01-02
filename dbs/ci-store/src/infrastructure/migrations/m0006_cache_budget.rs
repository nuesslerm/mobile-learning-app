use sea_orm::{DbErr, Schema};
use sea_orm_migration::prelude::{MigrationName, MigrationTrait, SchemaManager, Table};

use crate::infrastructure::entities as e;

/// The cache budget verdicts: one row per cache provider saying whether its billed spend reached the hard stop.
pub struct M0006CacheBudget;

impl MigrationName for M0006CacheBudget {
    fn name(&self) -> &str {
        "m0006_cache_budget"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for M0006CacheBudget {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let schema = Schema::new(manager.get_database_backend());
        manager.create_table(schema.create_table_from_entity(e::cache_budget::Entity).if_not_exists().to_owned()).await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager.drop_table(Table::drop().table(e::cache_budget::Entity).if_exists().to_owned()).await
    }
}
