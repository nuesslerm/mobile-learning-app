use sea_orm::{ConnectionTrait, DbErr, Schema};
use sea_orm_migration::prelude::{MigrationName, MigrationTrait, SchemaManager, Table};

use crate::infrastructure::entities as e;

/// The generic row tables (test results, `wf` usage, health reports), with the names and columns the JSON-row layout gave them, so a database made before this migration is read as it is.
pub struct M0002RowTables;

impl MigrationName for M0002RowTables {
    fn name(&self) -> &str {
        "m0002_row_tables"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for M0002RowTables {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        let schema = Schema::new(db.get_database_backend());
        manager.create_table(schema.create_table_from_entity(e::test_result::Entity).if_not_exists().to_owned()).await?;
        manager.create_table(schema.create_table_from_entity(e::wf_usage::Entity).if_not_exists().to_owned()).await?;
        manager.create_table(schema.create_table_from_entity(e::health_report::Entity).if_not_exists().to_owned()).await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager.drop_table(Table::drop().table(e::health_report::Entity).if_exists().to_owned()).await?;
        manager.drop_table(Table::drop().table(e::wf_usage::Entity).if_exists().to_owned()).await?;
        manager.drop_table(Table::drop().table(e::test_result::Entity).if_exists().to_owned()).await?;
        Ok(())
    }
}
