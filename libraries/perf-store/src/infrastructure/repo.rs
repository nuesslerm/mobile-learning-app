use sea_orm::{ActiveModelTrait, ColumnTrait, Database, DatabaseConnection, DbErr, EntityTrait, QueryFilter, QueryOrder, QuerySelect, TransactionTrait};
use sea_orm_migration::MigratorTrait;

use super::entities::{perf_frames, perf_profile, perf_regression, perf_resources, perf_run, perf_span};
use super::migrations::Migrator;
use crate::application::ports::{PerfReader, PerfReport, PerfWriter, StoreError};
use crate::domain::records::{PerfRun, Regression};

fn backend(e: DbErr) -> StoreError {
    StoreError::Backend(e.to_string())
}

/// The SeaORM adapter over one SQLite file.
pub struct SqlitePerfStore {
    db: DatabaseConnection,
}

impl SqlitePerfStore {
    /// Opens (creating when absent) the database at `url` (`sqlite://path?mode=rwc` or `sqlite::memory:`) and applies the migrations.
    pub async fn connect(url: &str) -> Result<Self, StoreError> {
        let db = Database::connect(url).await.map_err(backend)?;
        Migrator::up(&db, None).await.map_err(backend)?;
        Ok(Self { db })
    }
}

#[async_trait::async_trait]
impl PerfWriter for SqlitePerfStore {
    async fn write(&self, report: &PerfReport) -> Result<(), StoreError> {
        let id = report.run.id.clone();
        let tx = self.db.begin().await.map_err(backend)?;
        perf_frames::Entity::delete_many().filter(perf_frames::Column::PerfRunId.eq(&id)).exec(&tx).await.map_err(backend)?;
        perf_profile::Entity::delete_many().filter(perf_profile::Column::PerfRunId.eq(&id)).exec(&tx).await.map_err(backend)?;
        perf_resources::Entity::delete_many().filter(perf_resources::Column::PerfRunId.eq(&id)).exec(&tx).await.map_err(backend)?;
        perf_span::Entity::delete_many().filter(perf_span::Column::PerfRunId.eq(&id)).exec(&tx).await.map_err(backend)?;
        perf_run::Entity::delete_by_id(id).exec(&tx).await.map_err(backend)?;
        perf_run::ActiveModel::from(report.run.clone()).insert(&tx).await.map_err(backend)?;
        if let Some(frames) = &report.frames {
            perf_frames::ActiveModel::from(frames.clone()).insert(&tx).await.map_err(backend)?;
        }
        if let Some(resources) = &report.resources {
            perf_resources::ActiveModel::from(resources.clone()).insert(&tx).await.map_err(backend)?;
        }
        for chunk in report.profile.chunks(500) {
            perf_profile::Entity::insert_many(chunk.iter().cloned().map(perf_profile::ActiveModel::from)).exec(&tx).await.map_err(backend)?;
        }
        for chunk in report.spans.chunks(500) {
            perf_span::Entity::insert_many(chunk.iter().cloned().map(perf_span::ActiveModel::from)).exec(&tx).await.map_err(backend)?;
        }
        tx.commit().await.map_err(backend)
    }

    async fn write_regressions(&self, regressions: &[Regression]) -> Result<(), StoreError> {
        let tx = self.db.begin().await.map_err(backend)?;
        for r in regressions {
            perf_regression::Entity::delete_by_id((r.perf_run_id.clone(), r.metric.clone())).exec(&tx).await.map_err(backend)?;
            perf_regression::ActiveModel::from(r.clone()).insert(&tx).await.map_err(backend)?;
        }
        tx.commit().await.map_err(backend)
    }
}

#[async_trait::async_trait]
impl PerfReader for SqlitePerfStore {
    async fn report(&self, perf_run_id: &str) -> Result<Option<PerfReport>, StoreError> {
        let Some(run) = perf_run::Entity::find_by_id(perf_run_id).one(&self.db).await.map_err(backend)? else {
            return Ok(None);
        };
        let frames = perf_frames::Entity::find_by_id(perf_run_id).one(&self.db).await.map_err(backend)?;
        let resources = perf_resources::Entity::find_by_id(perf_run_id).one(&self.db).await.map_err(backend)?;
        let profile = perf_profile::Entity::find().filter(perf_profile::Column::PerfRunId.eq(perf_run_id)).all(&self.db).await.map_err(backend)?;
        let spans = perf_span::Entity::find().filter(perf_span::Column::PerfRunId.eq(perf_run_id)).all(&self.db).await.map_err(backend)?;
        Ok(Some(PerfReport {
            run: run.into(),
            frames: frames.map(Into::into),
            profile: profile.into_iter().map(Into::into).collect(),
            resources: resources.map(Into::into),
            spans: spans.into_iter().map(Into::into).collect(),
        }))
    }

    async fn recent(&self, platform: &str, journey: &str, limit: u64) -> Result<Vec<PerfRun>, StoreError> {
        let rows = perf_run::Entity::find()
            .filter(perf_run::Column::Platform.eq(platform))
            .filter(perf_run::Column::Journey.eq(journey))
            .order_by_desc(perf_run::Column::RecordedAt)
            .limit(limit)
            .all(&self.db)
            .await
            .map_err(backend)?;
        Ok(rows.into_iter().map(Into::into).collect())
    }

    async fn regressions(&self, perf_run_id: &str) -> Result<Vec<Regression>, StoreError> {
        let rows = perf_regression::Entity::find().filter(perf_regression::Column::PerfRunId.eq(perf_run_id)).all(&self.db).await.map_err(backend)?;
        Ok(rows.into_iter().map(Into::into).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::regression::find_regressions;
    use crate::domain::records::FrameSeries;

    fn report(id: &str, recorded_at: i64, p95: f64) -> PerfReport {
        PerfReport {
            run: PerfRun { id: id.into(), ci_run_id: "1".into(), job: "perf".into(), journey: "editor".into(), platform: "android".into(), device: "emu".into(), skin: None, app_sha: "abc".into(), boot_ms: Some(68_000), outcome: "passed".into(), recorded_at },
            frames: Some(FrameSeries { perf_run_id: id.into(), frames: 200, janky_frames: 4, janky_pct: 2.0, p50_ms: 8.0, p95_ms: p95, p99_ms: p95 + 4.0, loop_growth_bytes: Some(10) }),
            profile: vec![],
            resources: None,
            spans: vec![],
        }
    }

    #[tokio::test]
    async fn given_two_runs_when_written_and_read_back_then_the_report_round_trips_and_the_regression_is_stored() {
        let store = SqlitePerfStore::connect("sqlite::memory:").await.unwrap();
        let (a, b) = (report("a", 1, 10.0), report("b", 2, 20.0));
        store.write(&a).await.unwrap();
        store.write(&b).await.unwrap();
        store.write(&b).await.unwrap();
        assert_eq!(store.report("b").await.unwrap(), Some(b.clone()));
        assert_eq!(store.recent("android", "editor", 10).await.unwrap().iter().map(|r| r.id.as_str()).collect::<Vec<_>>(), ["b", "a"]);
        let found = find_regressions(&b, &a, 10.0);
        store.write_regressions(&found).await.unwrap();
        assert_eq!(store.regressions("b").await.unwrap().len(), found.len());
    }
}
