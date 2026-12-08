use sea_orm::{ConnectionTrait, DbErr, Schema};
use sea_orm_migration::prelude::{MigrationName, MigrationTrait, SchemaManager, Table};

use crate::infrastructure::entities as e;

/// Every table of this store, created from its entity. The tables of the layout it replaces stay until `m0002_drop_legacy`, so callers move one table family at a time.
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
        let schema = Schema::new(db.get_database_backend());
        manager.create_table(schema.create_table_from_entity(e::perf_run::Entity).if_not_exists().to_owned()).await?;
        manager.create_table(schema.create_table_from_entity(e::perf_frames::Entity).if_not_exists().to_owned()).await?;
        manager.create_table(schema.create_table_from_entity(e::perf_profile::Entity).if_not_exists().to_owned()).await?;
        manager.create_table(schema.create_table_from_entity(e::perf_resources::Entity).if_not_exists().to_owned()).await?;
        manager.create_table(schema.create_table_from_entity(e::perf_span::Entity).if_not_exists().to_owned()).await?;
        manager.create_table(schema.create_table_from_entity(e::perf_regression::Entity).if_not_exists().to_owned()).await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager.drop_table(Table::drop().table(e::perf_regression::Entity).if_exists().to_owned()).await?;
        manager.drop_table(Table::drop().table(e::perf_span::Entity).if_exists().to_owned()).await?;
        manager.drop_table(Table::drop().table(e::perf_resources::Entity).if_exists().to_owned()).await?;
        manager.drop_table(Table::drop().table(e::perf_profile::Entity).if_exists().to_owned()).await?;
        manager.drop_table(Table::drop().table(e::perf_frames::Entity).if_exists().to_owned()).await?;
        manager.drop_table(Table::drop().table(e::perf_run::Entity).if_exists().to_owned()).await?;
        Ok(())
    }
}
