use sea_orm::ActiveValue::Set;
use sea_orm::{ColumnTrait, DbErr, EntityTrait, QueryFilter, QueryOrder, TransactionTrait};

use super::entities::ci_metric;
use super::repo::SqliteCiStore;
use crate::application::ports::StoreError;
use crate::application::ports::metrics::{MetricsReader, MetricsWriter};
use crate::domain::metrics::CiMetric;

fn backend(e: DbErr) -> StoreError {
    StoreError::Backend(e.to_string())
}

const CHUNK: usize = 150;

impl From<CiMetric> for ci_metric::ActiveModel {
    fn from(r: CiMetric) -> Self {
        Self { run_id: Set(r.run_id), ts: Set(r.ts), metric: Set(r.metric), scope: Set(r.scope), name: Set(r.name), value: Set(r.value) }
    }
}

impl From<ci_metric::Model> for CiMetric {
    fn from(m: ci_metric::Model) -> Self {
        Self { run_id: m.run_id, ts: m.ts, metric: m.metric, scope: m.scope, name: m.name, value: m.value }
    }
}

#[async_trait::async_trait]
impl MetricsWriter for SqliteCiStore {
    async fn record_metrics(&self, rows: &[CiMetric]) -> Result<(), StoreError> {
        let tx = self.db.begin().await.map_err(backend)?;
        for chunk in rows.chunks(CHUNK) {
            ci_metric::Entity::insert_many(chunk.iter().cloned().map(ci_metric::ActiveModel::from)).on_conflict_do_nothing().exec(&tx).await.map_err(backend)?;
        }
        tx.commit().await.map_err(backend)
    }
}

#[async_trait::async_trait]
impl MetricsReader for SqliteCiStore {
    async fn metrics_of_run(&self, run_id: &str) -> Result<Vec<CiMetric>, StoreError> {
        let rows = ci_metric::Entity::find().filter(ci_metric::Column::RunId.eq(run_id)).order_by_asc(ci_metric::Column::Ts).order_by_asc(ci_metric::Column::Metric).all(&self.db).await.map_err(backend)?;
        Ok(rows.into_iter().map(Into::into).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reading(run: &str, ts: i64, name: &str, value: f64) -> CiMetric {
        CiMetric { run_id: run.into(), ts, metric: "ci.targets.count".into(), scope: "core-tests".into(), name: name.into(), value }
    }

    #[tokio::test]
    async fn given_readings_of_two_runs_when_one_is_read_then_its_readings_come_oldest_first() {
        let store = SqliteCiStore::connect("sqlite::memory:").await.unwrap();
        store.record_metrics(&[reading("1", 20, "hit", 4.0), reading("1", 10, "ran", 2.0), reading("2", 5, "ran", 9.0)]).await.unwrap();

        let rows = store.metrics_of_run("1").await.unwrap();

        assert_eq!(rows, [reading("1", 10, "ran", 2.0), reading("1", 20, "hit", 4.0)]);
    }

    #[tokio::test]
    async fn given_a_stored_reading_when_the_same_key_is_recorded_again_then_the_first_value_is_kept() {
        let store = SqliteCiStore::connect("sqlite::memory:").await.unwrap();
        store.record_metrics(&[reading("1", 10, "ran", 2.0)]).await.unwrap();

        store.record_metrics(&[reading("1", 10, "ran", 99.0), reading("1", 10, "ran", 98.0)]).await.unwrap();

        assert_eq!(store.metrics_of_run("1").await.unwrap(), [reading("1", 10, "ran", 2.0)]);
    }

    #[tokio::test]
    async fn given_more_readings_than_one_chunk_when_recorded_then_all_are_stored() {
        let store = SqliteCiStore::connect("sqlite::memory:").await.unwrap();
        let rows: Vec<CiMetric> = (0..400).map(|i| reading("1", i, "ran", i as f64)).collect();

        store.record_metrics(&rows).await.unwrap();

        assert_eq!(store.metrics_of_run("1").await.unwrap().len(), 400);
    }
}
