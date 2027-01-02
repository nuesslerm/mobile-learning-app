use sea_orm::{ActiveModelTrait, ColumnTrait, Condition, ConnectOptions, Database, DatabaseConnection, DbErr, EntityTrait, QueryFilter, QueryOrder, QuerySelect, TransactionTrait};
use sea_orm_migration::MigratorTrait;

use super::entities::{perf_frames, perf_profile, perf_regression, perf_resources, perf_run, perf_span};
use super::migrations::Migrator;
use crate::application::ports::{FrameQuery, JourneyKey, PerfReader, PerfStore, PerfWriter, ProfilePoint, SeriesCount, StoreError};
use crate::domain::measured::{MetricPoint, PerfReport};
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
        Self::connect_with(ConnectOptions::new(url)).await
    }

    async fn connect_with(options: ConnectOptions) -> Result<Self, StoreError> {
        let db = Database::connect(options).await.map_err(backend)?;
        Migrator::up(&db, None).await.map_err(backend)?;
        Ok(Self { db })
    }

    /// Opens the file at `path`; the rollback journal keeps it one self-contained file that a copy or a seal can read.
    pub async fn open_file(path: &std::path::Path) -> Result<Self, StoreError> {
        let mut options = ConnectOptions::new(format!("sqlite://{}?mode=rwc", path.display()));
        options.map_sqlx_sqlite_opts(|o| o.journal_mode(sea_orm::sqlx::sqlite::SqliteJournalMode::Delete));
        Self::connect_with(options).await
    }

    /// Closes the connections, so the file is a plain SQLite file whenever another tool (a raw SQL connection, the sealing) touches it.
    pub async fn close(&self) -> Result<(), StoreError> {
        self.db.close_by_ref().await.map_err(backend)
    }

    async fn report_of(&self, run: perf_run::Model) -> Result<PerfReport, StoreError> {
        let id = run.id.clone();
        let frames = perf_frames::Entity::find_by_id(&id).one(&self.db).await.map_err(backend)?;
        let resources = perf_resources::Entity::find_by_id(&id).one(&self.db).await.map_err(backend)?;
        let profile = perf_profile::Entity::find().filter(perf_profile::Column::PerfRunId.eq(&id)).all(&self.db).await.map_err(backend)?;
        let spans = perf_span::Entity::find().filter(perf_span::Column::PerfRunId.eq(&id)).all(&self.db).await.map_err(backend)?;
        Ok(PerfReport {
            run: run.into(),
            frames: frames.map(Into::into),
            profile: profile.into_iter().map(Into::into).collect(),
            resources: resources.map(Into::into),
            spans: spans.into_iter().map(Into::into).collect(),
        })
    }
}

#[async_trait::async_trait]
impl PerfWriter for SqlitePerfStore {
    async fn prune_before(&self, cutoff_s: i64) -> Result<(), StoreError> {
        let old: Vec<String> = perf_run::Entity::find().select_only().column(perf_run::Column::Id).filter(perf_run::Column::RecordedAt.lt(cutoff_s)).into_tuple().all(&self.db).await.map_err(backend)?;
        let tx = self.db.begin().await.map_err(backend)?;
        for ids in old.chunks(500) {
            perf_frames::Entity::delete_many().filter(perf_frames::Column::PerfRunId.is_in(ids.to_vec())).exec(&tx).await.map_err(backend)?;
            perf_profile::Entity::delete_many().filter(perf_profile::Column::PerfRunId.is_in(ids.to_vec())).exec(&tx).await.map_err(backend)?;
            perf_regression::Entity::delete_many().filter(perf_regression::Column::PerfRunId.is_in(ids.to_vec())).exec(&tx).await.map_err(backend)?;
            perf_resources::Entity::delete_many().filter(perf_resources::Column::PerfRunId.is_in(ids.to_vec())).exec(&tx).await.map_err(backend)?;
            perf_span::Entity::delete_many().filter(perf_span::Column::PerfRunId.is_in(ids.to_vec())).exec(&tx).await.map_err(backend)?;
            perf_run::Entity::delete_many().filter(perf_run::Column::Id.is_in(ids.to_vec())).exec(&tx).await.map_err(backend)?;
        }
        tx.commit().await.map_err(backend)
    }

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
impl PerfStore for SqlitePerfStore {
    async fn close(&self) -> Result<(), StoreError> {
        SqlitePerfStore::close(self).await
    }
}

#[async_trait::async_trait]
impl PerfReader for SqlitePerfStore {
    async fn report(&self, perf_run_id: &str) -> Result<Option<PerfReport>, StoreError> {
        match perf_run::Entity::find_by_id(perf_run_id).one(&self.db).await.map_err(backend)? {
            Some(run) => Ok(Some(self.report_of(run).await?)),
            None => Ok(None),
        }
    }

    async fn recent(&self, platform: &str, journey: &str, limit: u64) -> Result<Vec<PerfRun>, StoreError> {
        let mut select = perf_run::Entity::find()
            .filter(perf_run::Column::Platform.eq(platform))
            .filter(perf_run::Column::Journey.eq(journey))
            .order_by_desc(perf_run::Column::RecordedAt)
            .order_by_desc(perf_run::Column::Id);
        if limit > 0 {
            select = select.limit(limit);
        }
        let rows = select.all(&self.db).await.map_err(backend)?;
        Ok(rows.into_iter().map(Into::into).collect())
    }

    async fn regressions(&self, perf_run_id: &str) -> Result<Vec<Regression>, StoreError> {
        let rows = perf_regression::Entity::find().filter(perf_regression::Column::PerfRunId.eq(perf_run_id)).all(&self.db).await.map_err(backend)?;
        Ok(rows.into_iter().map(Into::into).collect())
    }

    async fn baseline(&self, run: &PerfRun) -> Result<Option<PerfReport>, StoreError> {
        let earlier = Condition::any().add(perf_run::Column::RecordedAt.lt(run.recorded_at)).add(Condition::all().add(perf_run::Column::RecordedAt.eq(run.recorded_at)).add(perf_run::Column::Id.lt(run.id.clone())));
        let found = perf_run::Entity::find()
            .filter(perf_run::Column::Platform.eq(&run.platform))
            .filter(perf_run::Column::Journey.eq(&run.journey))
            .filter(perf_run::Column::JourneyVersion.eq(run.journey_version))
            .filter(perf_run::Column::Source.eq(&run.source))
            .filter(perf_run::Column::Profile.eq(&run.profile))
            .filter(earlier)
            .order_by_desc(perf_run::Column::RecordedAt)
            .order_by_desc(perf_run::Column::Id)
            .one(&self.db)
            .await
            .map_err(backend)?;
        match found {
            Some(found) => Ok(Some(self.report_of(found).await?)),
            None => Ok(None),
        }
    }

    async fn metric_trend(&self, query: &FrameQuery) -> Result<Vec<MetricPoint>, StoreError> {
        let mut select = perf_run::Entity::find();
        if let Some(journey) = &query.journey {
            select = select.filter(perf_run::Column::Journey.eq(journey));
        }
        if let Some(source) = &query.source {
            select = select.filter(perf_run::Column::Source.eq(source));
        }
        if let Some(platform) = &query.platform {
            select = select.filter(perf_run::Column::Platform.eq(platform));
        }
        let runs = select.order_by_desc(perf_run::Column::RecordedAt).order_by_desc(perf_run::Column::Id).all(&self.db).await.map_err(backend)?;
        let mut kept: std::collections::HashMap<(String, String, String, String, i64, String), u64> = std::collections::HashMap::new();
        let mut points = Vec::new();
        for chunk in runs.chunks(500) {
            let ids: Vec<&String> = chunk.iter().map(|r| &r.id).collect();
            let frames = perf_frames::Entity::find().filter(perf_frames::Column::PerfRunId.is_in(ids)).all(&self.db).await.map_err(backend)?;
            let mut by_run: std::collections::HashMap<String, perf_frames::Model> = frames.into_iter().map(|f| (f.perf_run_id.clone(), f)).collect();
            for run in chunk {
                let Some(frames) = by_run.remove(&run.id) else { continue };
                let series: Vec<crate::domain::records::MetricSeries> = serde_json::from_str(&frames.metrics_json).unwrap_or_default();
                for metric in series.into_iter().filter(|m| query.metrics.is_empty() || query.metrics.contains(&m.name)) {
                    let key = (run.source.clone(), run.platform.clone(), run.profile.clone(), run.journey.clone(), run.journey_version, metric.name.clone());
                    let seen = kept.entry(key).or_insert(0);
                    if query.per_series > 0 && *seen >= query.per_series {
                        continue;
                    }
                    *seen += 1;
                    points.push(MetricPoint { run: run.clone().into(), metric });
                }
            }
        }
        Ok(points)
    }

    async fn profile_summaries(&self, platform: &str, limit: u64) -> Result<Vec<ProfilePoint>, StoreError> {
        let runs = perf_run::Entity::find().filter(perf_run::Column::Platform.eq(platform)).order_by_desc(perf_run::Column::RecordedAt).order_by_desc(perf_run::Column::Id).all(&self.db).await.map_err(backend)?;
        let mut points = Vec::new();
        for run in runs {
            let rows = perf_profile::Entity::find()
                .filter(perf_profile::Column::PerfRunId.eq(&run.id))
                .filter(perf_profile::Column::Component.eq(""))
                .order_by_asc(perf_profile::Column::Screen)
                .order_by_asc(perf_profile::Column::Interaction)
                .all(&self.db)
                .await
                .map_err(backend)?;
            for row in rows {
                points.push(ProfilePoint { run: run.clone().into(), sample: row.into() });
            }
            if limit > 0 && points.len() as u64 >= limit {
                points.truncate(limit as usize);
                break;
            }
        }
        Ok(points)
    }

    async fn reports(&self, source: Option<&str>) -> Result<Vec<PerfReport>, StoreError> {
        let mut select = perf_run::Entity::find();
        if let Some(source) = source {
            select = select.filter(perf_run::Column::Source.eq(source));
        }
        let mut out = Vec::new();
        for run in select.order_by_asc(perf_run::Column::RecordedAt).all(&self.db).await.map_err(backend)? {
            out.push(self.report_of(run).await?);
        }
        Ok(out)
    }

    async fn journeys(&self) -> Result<Vec<JourneyKey>, StoreError> {
        let runs = perf_run::Entity::find().all(&self.db).await.map_err(backend)?;
        let keys: std::collections::BTreeSet<JourneyKey> = runs.into_iter().map(|r| JourneyKey { platform: r.platform, journey: r.journey }).collect();
        Ok(keys.into_iter().collect())
    }

    async fn series_counts(&self) -> Result<Vec<SeriesCount>, StoreError> {
        let runs = perf_run::Entity::find().all(&self.db).await.map_err(backend)?;
        let mut counts: std::collections::BTreeMap<(String, String, String), (i64, i64)> = std::collections::BTreeMap::new();
        for run in runs {
            let metrics = match perf_frames::Entity::find_by_id(&run.id).one(&self.db).await.map_err(backend)? {
                Some(frames) => serde_json::from_str::<Vec<crate::domain::records::MetricSeries>>(&frames.metrics_json).map_or(0, |m| m.len() as i64),
                None => continue,
            };
            let entry = counts.entry((run.source, run.platform, run.profile)).or_default();
            entry.0 += metrics;
            entry.1 += 1;
        }
        Ok(counts.into_iter().map(|((source, platform, profile), (metrics, runs))| SeriesCount { source, platform, profile, metrics, runs }).collect())
    }

    async fn ci_run_ids(&self, platform: &str) -> Result<Vec<String>, StoreError> {
        let runs = perf_run::Entity::find().filter(perf_run::Column::Platform.eq(platform)).filter(perf_run::Column::CiRunId.ne("")).all(&self.db).await.map_err(backend)?;
        let mut ids: Vec<String> = runs.into_iter().map(|r| r.ci_run_id).collect();
        ids.sort();
        ids.dedup();
        Ok(ids)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::regression::find_regressions;
    use crate::domain::records::{FrameSeries, MetricSeries};

    fn report(id: &str, recorded_at: i64, p95: f64) -> PerfReport {
        PerfReport {
            run: PerfRun { id: id.into(), ci_run_id: "1".into(), job: "perf".into(), journey: "editor".into(), platform: "android".into(), device: "emu".into(), skin: None, app_sha: "abc".into(), boot_ms: Some(68_000), outcome: "passed".into(), recorded_at, journey_version: 2, source: "ci".into(), profile: "redroid".into(), build_id: Some("b-1".into()) },
            frames: Some(FrameSeries { perf_run_id: id.into(), frames: 200, janky_frames: 4, janky_pct: 2.0, p50_ms: 8.0, p95_ms: p95, p99_ms: p95 + 4.0, loop_growth_bytes: Some(10), metrics: vec![MetricSeries { name: "android.frameP95Ms".into(), unit: "ms".into(), median: p95, min: p95, max: p95, samples: vec![p95] }], memory_json: Some("[[1,2]]".into()) }),
            profile: vec![],
            resources: None,
            spans: vec![],
        }
    }

    #[tokio::test]
    async fn given_runs_on_both_sides_of_a_cutoff_when_pruned_then_only_the_newer_run_and_its_frames_stay() {
        let store = SqlitePerfStore::connect("sqlite::memory:").await.unwrap();
        store.write(&report("old", 100, 10.0)).await.unwrap();
        store.write(&report("new", 300, 10.0)).await.unwrap();

        store.prune_before(200).await.unwrap();

        assert!(store.report("old").await.unwrap().is_none());
        assert!(store.report("new").await.unwrap().unwrap().frames.is_some());
        assert_eq!(perf_frames::Entity::find().all(&store.db).await.unwrap().len(), 1);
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

    #[tokio::test]
    async fn given_runs_of_two_series_when_the_trend_is_read_then_each_series_keeps_its_newest_runs_newest_first() {
        let store = SqlitePerfStore::connect("sqlite::memory:").await.unwrap();
        for (id, at, p95) in [("a", 1, 10.0), ("b", 2, 11.0), ("c", 3, 12.0)] {
            store.write(&report(id, at, p95)).await.unwrap();
        }
        let mut other = report("d", 4, 99.0);
        other.run.profile = "pixel".into();
        store.write(&other).await.unwrap();
        let query = FrameQuery { journey: Some("editor".into()), source: Some("ci".into()), metrics: vec!["android.frameP95Ms".into()], per_series: 2, ..FrameQuery::default() };
        let points = store.metric_trend(&query).await.unwrap();
        let seen: Vec<(&str, f64)> = points.iter().map(|p| (p.run.id.as_str(), p.metric.median)).collect();
        assert_eq!(seen, [("d", 99.0), ("c", 12.0), ("b", 11.0)]);
    }

    #[tokio::test]
    async fn given_runs_with_different_profiles_when_the_baseline_is_asked_then_it_is_the_previous_run_of_the_same_series_with_its_new_fields() {
        let store = SqlitePerfStore::connect("sqlite::memory:").await.unwrap();
        let (a, mut other, c) = (report("a", 1, 10.0), report("b", 2, 50.0), report("c", 3, 12.0));
        other.run.profile = "pixel".into();
        for r in [&a, &other, &c] {
            store.write(r).await.unwrap();
        }
        let baseline = store.baseline(&c.run).await.unwrap().unwrap();
        assert_eq!(baseline, a);
        assert_eq!((baseline.run.journey_version, baseline.run.source.as_str(), baseline.run.build_id.as_deref()), (2, "ci", Some("b-1")));
        assert_eq!(store.baseline(&a.run).await.unwrap(), None);
    }

    #[tokio::test]
    async fn given_a_file_store_when_reopened_then_the_rows_and_the_ci_run_ids_persist() {
        let dir = std::env::temp_dir().join(format!("perf-store-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("rows.sqlite");
        let mut run = report("a", 1, 10.0);
        run.run.ci_run_id = "77".into();
        SqlitePerfStore::open_file(&path).await.unwrap().write(&run).await.unwrap();
        let reopened = SqlitePerfStore::open_file(&path).await.unwrap();
        assert_eq!(reopened.ci_run_ids("android").await.unwrap(), ["77"]);
        assert_eq!(reopened.series_counts().await.unwrap(), [SeriesCount { source: "ci".into(), platform: "android".into(), profile: "redroid".into(), metrics: 1, runs: 1 }]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[tokio::test]
    async fn given_a_database_that_still_holds_legacy_tables_when_the_store_connects_then_they_are_dropped_and_the_stored_run_stays() {
        use sea_orm::{ConnectionTrait, Statement};
        let dir = std::env::temp_dir().join(format!("perf-store-legacy-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("rows.sqlite");
        let store = SqlitePerfStore::open_file(&path).await.unwrap();
        store.write(&report("a", 1, 10.0)).await.unwrap();
        for table in ["APP_FRAME_METRICS", "APP_REACT_METRICS", "APP_SCREEN_COMMITS"] {
            store.db.execute_unprepared(&format!("CREATE TABLE {table} (RUN_ID TEXT)")).await.unwrap();
        }
        store.db.execute_unprepared("DELETE FROM perf_seaql_migrations WHERE version = 'm0002_drop_legacy'").await.unwrap();
        store.close().await.unwrap();

        let reopened = SqlitePerfStore::open_file(&path).await.unwrap();

        let legacy = reopened.db.query_all_raw(Statement::from_string(sea_orm::DatabaseBackend::Sqlite, "SELECT name FROM sqlite_master WHERE name LIKE 'APP_%'")).await.unwrap();
        assert_eq!(legacy.len(), 0);
        assert_eq!(reopened.report("a").await.unwrap(), Some(report("a", 1, 10.0)));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
