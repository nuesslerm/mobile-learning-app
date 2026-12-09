use sea_orm::{ConnectionTrait, DbErr, Schema};
use sea_orm_migration::prelude::{Alias, ColumnDef, MigrationName, MigrationTrait, SchemaManager, Table};

use crate::infrastructure::entities as e;

/// A test's failure (message, location, the first stack lines) on `CI_TEST`, its steps (`CI_TEST_STEP`) and what each test binary counted (`CI_TEST_TOTAL`).
pub struct M0004TestDetail;

impl MigrationName for M0004TestDetail {
    fn name(&self) -> &str {
        "m0004_test_detail"
    }
}

const COLUMNS: [&str; 3] = ["failure", "location", "stack"];

#[async_trait::async_trait]
impl MigrationTrait for M0004TestDetail {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        // a database `m0001_init` made from today's entity has the columns already
        for column in COLUMNS {
            if !manager.has_column("CI_TEST", column).await? {
                manager.alter_table(Table::alter().table(Alias::new("CI_TEST")).add_column(ColumnDef::new(Alias::new(column)).string().null()).to_owned()).await?;
            }
        }
        let db = manager.get_connection();
        let schema = Schema::new(db.get_database_backend());
        manager.create_table(schema.create_table_from_entity(e::ci_test_step::Entity).if_not_exists().to_owned()).await?;
        manager.create_table(schema.create_table_from_entity(e::ci_test_total::Entity).if_not_exists().to_owned()).await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager.drop_table(Table::drop().table(e::ci_test_total::Entity).if_exists().to_owned()).await?;
        manager.drop_table(Table::drop().table(e::ci_test_step::Entity).if_exists().to_owned()).await
    }
}
