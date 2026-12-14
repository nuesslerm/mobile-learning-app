use sea_orm::{ConnectionTrait, DbErr, TransactionTrait};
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
        vec![
            Box::new(Crawl),
            Box::new(Screenshots),
            Box::new(ScreenshotVersions),
            Box::new(Dispositions),
        ]
    }
}

struct Dispositions;

impl MigrationName for Dispositions {
    fn name(&self) -> &str {
        "m0004_dispositions"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for Dispositions {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .get_connection()
            .execute_unprepared(include_str!("0004_dispositions.sql"))
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("frontier_dispositions"))
                    .to_owned(),
            )
            .await
    }
}

struct ScreenshotVersions;

impl MigrationName for ScreenshotVersions {
    fn name(&self) -> &str {
        "m0003_screenshot_versions"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for ScreenshotVersions {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        rebuild_screenshot_members(manager, "archive, source, source_sha256").await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        rebuild_screenshot_members(manager, "archive, source").await
    }
}

async fn rebuild_screenshot_members(
    manager: &SchemaManager<'_>,
    primary_key: &str,
) -> Result<(), DbErr> {
    let db = manager.get_connection().begin().await?;
    let migration =
        include_str!("0003_screenshot_versions.sql").replace("{primary_key}", primary_key);
    db.execute_unprepared(&migration).await?;
    db.commit().await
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

struct Screenshots;

impl MigrationName for Screenshots {
    fn name(&self) -> &str {
        "m0002_screenshots"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for Screenshots {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .get_connection()
            .execute_unprepared(include_str!("0002_screenshots.sql"))
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        for name in [
            "screenshot_members",
            "screenshot_archive_runs",
            "screenshot_archives",
        ] {
            manager
                .drop_table(Table::drop().table(Alias::new(name)).to_owned())
                .await?;
        }
        manager
            .get_connection()
            .execute_unprepared("ALTER TABLE snapshots DROP COLUMN screenshot_sha256")
            .await?;
        Ok(())
    }
}
