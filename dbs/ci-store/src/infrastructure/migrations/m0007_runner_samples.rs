use sea_orm::{DbErr, Schema};
use sea_orm_migration::prelude::{Alias, ColumnDef, MigrationName, MigrationTrait, SchemaManager, Table};

use crate::infrastructure::entities as e;

/// The runner sampler's readings (`CI_SAMPLE`, one row per job and second) and the shard job a task ran in (`CI_TASK.shard`).
pub struct M0007RunnerSamples;

impl MigrationName for M0007RunnerSamples {
    fn name(&self) -> &str {
        "m0007_runner_samples"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for M0007RunnerSamples {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        // a database `m0001_init` made from today's entity has the column already
        if !manager.has_column("CI_TASK", "shard").await? {
            manager.alter_table(Table::alter().table(Alias::new("CI_TASK")).add_column(ColumnDef::new(Alias::new("shard")).string().null()).to_owned()).await?;
        }
        let schema = Schema::new(manager.get_database_backend());
        manager.create_table(schema.create_table_from_entity(e::ci_sample::Entity).if_not_exists().to_owned()).await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager.drop_table(Table::drop().table(e::ci_sample::Entity).if_exists().to_owned()).await
    }
}

#[cfg(test)]
mod tests {
    use sea_orm::ActiveValue::Set;
    use sea_orm::{Database, EntityTrait, QueryOrder};
    use sea_orm_migration::MigratorTrait;

    use super::*;
    use crate::infrastructure::migrations::Migrator;

    fn task(run: &str, shard: Option<&str>) -> e::ci_task::ActiveModel {
        e::ci_task::ActiveModel {
            run_id: Set(run.into()), area: Set(String::new()), task: Set("crate-pipeline:test".into()), hash: Set("h".into()), sha: Set("a".into()), ts: Set(1), job: Set("rust-flow".into()), outcome: Set("ran".into()), ms: Set(1), passed: Set(1),
            shard: shard.map_or(sea_orm::ActiveValue::NotSet, |s| Set(Some(s.into()))),
            ..Default::default()
        }
    }

    #[tokio::test]
    async fn given_a_database_migrated_to_m0006_whose_task_table_lacks_the_shard_when_m0007_runs_then_old_rows_stay_without_a_shard_and_new_rows_store_one() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        Migrator::up(&db, Some(6)).await.unwrap();
        let manager = SchemaManager::new(&db);
        // `m0001_init` makes the table from today's entity, so a database of before 0.6 is the one without the column
        manager.alter_table(Table::alter().table(Alias::new("CI_TASK")).drop_column(Alias::new("shard")).to_owned()).await.unwrap();
        assert!(!manager.has_column("CI_TASK", "shard").await.unwrap());
        e::ci_task::Entity::insert(task("old", None)).exec_without_returning(&db).await.unwrap();

        Migrator::up(&db, None).await.unwrap();

        e::ci_task::Entity::insert(task("new", Some("rust-flow 16/29"))).exec_without_returning(&db).await.unwrap();
        let shards: Vec<(String, Option<String>)> = e::ci_task::Entity::find().order_by_asc(e::ci_task::Column::RunId).all(&db).await.unwrap().into_iter().map(|t| (t.run_id, t.shard)).collect();
        assert_eq!(shards, [("new".to_string(), Some("rust-flow 16/29".to_string())), ("old".to_string(), None)]);
        assert!(manager.has_table("CI_SAMPLE").await.unwrap());
    }
}
