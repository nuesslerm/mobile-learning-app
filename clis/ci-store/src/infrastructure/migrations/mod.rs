mod m0001_init;
mod m0002_row_tables;

pub use m0001_init::M0001Init;
pub use m0002_row_tables::M0002RowTables;
use sea_orm_migration::prelude::{MigrationTrait, MigratorTrait};

pub struct Migrator;

#[async_trait::async_trait]
impl MigratorTrait for Migrator {
    fn migrations() -> Vec<Box<dyn MigrationTrait>> {
        vec![Box::new(M0001Init), Box::new(M0002RowTables)]
    }
}
