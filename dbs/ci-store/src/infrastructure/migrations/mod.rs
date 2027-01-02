mod m0001_init;
mod m0002_row_tables;
mod m0003_drop_legacy;
mod m0004_test_detail;
mod m0005_area;
mod m0006_cache_budget;
mod m0007_runner_samples;
mod m0008_plan;
mod m0009_roles;
mod m0010_traces;

pub use m0001_init::M0001Init;
pub use m0002_row_tables::M0002RowTables;
pub use m0003_drop_legacy::M0003DropLegacy;
pub use m0004_test_detail::M0004TestDetail;
pub use m0005_area::M0005Area;
pub use m0006_cache_budget::M0006CacheBudget;
pub use m0007_runner_samples::M0007RunnerSamples;
pub use m0008_plan::M0008Plan;
pub use m0009_roles::M0009Roles;
pub use m0010_traces::M0010Traces;
use sea_orm_migration::prelude::{Alias, DynIden, IntoIden, MigrationTrait, MigratorTrait};

pub struct Migrator;

#[async_trait::async_trait]
impl MigratorTrait for Migrator {
    /// Its own bookkeeping table, so the perf store's migrations in the same database file never see these as foreign or missing.
    fn migration_table_name() -> DynIden {
        Alias::new("ci_seaql_migrations").into_iden()
    }

    fn migrations() -> Vec<Box<dyn MigrationTrait>> {
        vec![Box::new(M0001Init), Box::new(M0002RowTables), Box::new(M0003DropLegacy), Box::new(M0004TestDetail), Box::new(M0005Area), Box::new(M0006CacheBudget), Box::new(M0007RunnerSamples), Box::new(M0008Plan), Box::new(M0009Roles), Box::new(M0010Traces)]
    }
}
