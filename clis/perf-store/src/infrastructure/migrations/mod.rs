mod m0001_init;

pub use m0001_init::M0001Init;
use sea_orm_migration::prelude::{DynIden, IntoIden, Alias, MigrationTrait, MigratorTrait};

pub struct Migrator;

#[async_trait::async_trait]
impl MigratorTrait for Migrator {
    /// Its own bookkeeping table, so another store's migrations in the same database file never see these as foreign or missing.
    fn migration_table_name() -> DynIden {
        Alias::new("perf_seaql_migrations").into_iden()
    }

    fn migrations() -> Vec<Box<dyn MigrationTrait>> {
        vec![Box::new(M0001Init)]
    }
}
