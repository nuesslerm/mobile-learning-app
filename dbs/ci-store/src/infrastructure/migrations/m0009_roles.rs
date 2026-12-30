use sea_orm::{ConnectionTrait, DbErr};
use sea_orm_migration::prelude::{Alias, MigrationName, MigrationTrait, SchemaManager, Table};

/// Readings and cache events are named by the role of a tool, not by its product, and the columns no writer fills are gone.
pub struct M0009Roles;

const METRICS: [(&str, &str); 3] = [("ci.nx.tasks", "ci.targets.count"), ("ci.nx.replay_ratio", "ci.targets.replay_ratio"), ("ci.nx.task_s", "ci.targets.seconds")];
const SCOPES: [(&str, &str); 6] = [("nx", "targets"), ("sccache", "compiler-store"), ("sccache-compiler", "compiler"), ("pnpm", "packages"), ("metro", "bundler"), ("playwright", "browsers")];
const LAYERS: [(&str, &str); 5] = [("nx", "targets"), ("sccache", "compiler"), ("pnpm", "packages"), ("metro", "bundler"), ("playwright", "browsers")];
const UNUSED: [(&str, &str); 8] = [
    ("CI_TASK", "cache_stage"),
    ("CI_TASK", "restored_key"),
    ("CI_TASK", "dir_has_hash"),
    ("CI_TASK", "db_has_hash"),
    ("CI_TASK", "miss_reason"),
    ("CI_TASK", "miss_detail"),
    ("CI_RUN", "baseline_run_id"),
    ("CI_RUN", "suggestion"),
];

impl MigrationName for M0009Roles {
    fn name(&self) -> &str {
        "m0009_roles"
    }
}

async fn rename(manager: &SchemaManager<'_>, table: &str, column: &str, names: &[(&str, &str)]) -> Result<(), DbErr> {
    for (old, new) in names {
        manager.get_connection().execute_unprepared(&format!("UPDATE OR REPLACE {table} SET {column} = '{new}' WHERE {column} = '{old}'")).await?;
    }
    Ok(())
}

#[async_trait::async_trait]
impl MigrationTrait for M0009Roles {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        rename(manager, "CI_METRIC", "metric", &METRICS).await?;
        rename(manager, "CI_METRIC", "scope", &SCOPES).await?;
        rename(manager, "CI_CACHE_EVENT", "layer", &LAYERS).await?;
        for (table, column) in UNUSED {
            // a database `m0001_init` made from today's entities never had them
            if manager.has_column(table, column).await? {
                manager.alter_table(Table::alter().table(Alias::new(table)).drop_column(Alias::new(column)).to_owned()).await?;
            }
        }
        Ok(())
    }

    async fn down(&self, _manager: &SchemaManager) -> Result<(), DbErr> {
        Err(DbErr::Migration("m0009_roles drops columns, so it has no way back".into()))
    }
}

#[cfg(test)]
mod tests {
    use sea_orm::{Database, EntityTrait, QueryOrder};
    use sea_orm_migration::MigratorTrait;

    use super::*;
    use crate::infrastructure::entities::{ci_cache_event, ci_metric, ci_task};
    use crate::infrastructure::migrations::Migrator;

    #[tokio::test]
    async fn given_a_database_of_before_m0009_with_product_names_and_the_unused_columns_when_it_is_migrated_then_every_row_stays_under_its_role_and_the_columns_are_gone() {
        // Given a database at m0008 with the columns of its time, one reading per cache and one cache event
        let db = Database::connect("sqlite::memory:").await.unwrap();
        Migrator::up(&db, Some(8)).await.unwrap();
        for (table, column) in UNUSED {
            db.execute_unprepared(&format!("ALTER TABLE {table} ADD COLUMN {column} TEXT")).await.unwrap();
        }
        for (metric, scope) in [("ci.nx.tasks", "tests"), ("ci.cache.requests", "nx"), ("ci.cache.requests", "sccache"), ("ci.cache.requests", "sccache-compiler")] {
            db.execute_unprepared(&format!("INSERT INTO CI_METRIC (run_id, ts, metric, scope, name, value) VALUES ('1', 1, '{metric}', '{scope}', 'hit', 2)")).await.unwrap();
        }
        db.execute_unprepared("INSERT INTO CI_CACHE_EVENT (run_id, ts, job, stage, shard, layer, phase, match_kind, outcome) VALUES ('1', 1, 'j', 's', '', 'pnpm', 'restore', 'exact', 'hit')").await.unwrap();
        db.execute_unprepared("INSERT INTO CI_TASK (run_id, area, task, hash, sha, ts, job, outcome, ms, passed, miss_reason) VALUES ('1', '', 't', 'h', 's', 1, 'j', 'ran', 1, 1, 'never-stored')").await.unwrap();

        // When it is migrated
        Migrator::up(&db, None).await.unwrap();

        // Then the readings and the event carry the names of the roles, the task is still there, and no unused column is
        let mut readings: Vec<(String, String)> = ci_metric::Entity::find().all(&db).await.unwrap().into_iter().map(|m| (m.metric, m.scope)).collect();
        readings.sort();
        let named = |metric: &str, scope: &str| (metric.to_string(), scope.to_string());
        assert_eq!(readings, [named("ci.cache.requests", "compiler"), named("ci.cache.requests", "compiler-store"), named("ci.cache.requests", "targets"), named("ci.targets.count", "tests")]);
        assert_eq!(ci_cache_event::Entity::find().one(&db).await.unwrap().unwrap().layer, "packages");
        assert_eq!(ci_task::Entity::find().order_by_asc(ci_task::Column::RunId).all(&db).await.unwrap().len(), 1);
        let manager = SchemaManager::new(&db);
        for (table, column) in UNUSED {
            assert!(!manager.has_column(table, column).await.unwrap(), "{table}.{column}");
        }
    }
}
