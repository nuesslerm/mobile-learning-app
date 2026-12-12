use sea_orm::{ConnectionTrait, DbErr};
use sea_orm_migration::prelude::{
    Alias, DynIden, IntoIden, MigrationName, MigrationTrait, MigratorTrait, SchemaManager, Table,
};

pub struct Migrator;

#[async_trait::async_trait]
impl MigratorTrait for Migrator {
    fn migration_table_name() -> DynIden {
        Alias::new("fuzzer_seaql_migrations").into_iden()
    }

    fn migrations() -> Vec<Box<dyn MigrationTrait>> {
        vec![Box::new(Crawl)]
    }
}

struct Crawl;

impl MigrationName for Crawl {
    fn name(&self) -> &str {
        "m0001_crawl"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for Crawl {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .get_connection()
            .execute_unprepared(include_str!("0001_crawl.sql"))
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        for name in [
            "imports",
            "recordings",
            "runs",
            "path_steps",
            "paths",
            "transitions",
            "interactions",
            "observations",
            "snapshots",
            "crawls",
            "builds",
            "fixtures",
        ] {
            manager
                .drop_table(Table::drop().table(Alias::new(name)).to_owned())
                .await?;
        }
        Ok(())
    }
}
