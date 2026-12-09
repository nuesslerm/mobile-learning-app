use sea_orm::{ConnectionTrait, DbErr};
use sea_orm_migration::prelude::{MigrationName, MigrationTrait, SchemaManager};

/// The tables of the layout this store replaced, which a database made before it may still hold.
const LEGACY: [&str; 3] = ["APP_FRAME_METRICS", "APP_REACT_METRICS", "APP_SCREEN_COMMITS"];

/// Drops every legacy table; the rows they held are not carried over.
pub struct M0002DropLegacy;

impl MigrationName for M0002DropLegacy {
    fn name(&self) -> &str {
        "m0002_drop_legacy"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for M0002DropLegacy {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        for table in LEGACY {
            db.execute_unprepared(&format!("DROP TABLE IF EXISTS {table}")).await?;
        }
        Ok(())
    }

    async fn down(&self, _manager: &SchemaManager) -> Result<(), DbErr> {
        Ok(())
    }
}
