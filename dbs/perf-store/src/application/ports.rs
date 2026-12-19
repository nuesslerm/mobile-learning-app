use crate::domain::records::{FrameSeries, MetricSeries, PerfRun, ProfileSample, Regression, ResourceSummary, Span};

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("{0}")]
    Backend(String),
    #[error("{0}")]
    NotFound(String),
}

/// Everything one journey run measured.
#[derive(Clone, Debug, PartialEq)]
pub struct PerfReport {
    pub run: PerfRun,
    pub frames: Option<FrameSeries>,
    pub profile: Vec<ProfileSample>,
    pub resources: Option<ResourceSummary>,
    pub spans: Vec<Span>,
}

/// Which frame measurements to read. An unset field matches everything; an empty `metrics` matches every metric.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FrameQuery {
    pub journey: Option<String>,
    pub source: Option<String>,
    pub platform: Option<String>,
    pub metrics: Vec<String>,
    /// How many runs to keep of each series (source, platform, profile, journey, version, metric); 0 keeps all.
    pub per_series: u64,
}

/// One metric of one run, as a point of its trend.
#[derive(Clone, Debug, PartialEq)]
pub struct MetricPoint {
    pub run: PerfRun,
    pub metric: MetricSeries,
}

/// A profile summary row (the `component` is empty) with the run that measured it.
#[derive(Clone, Debug, PartialEq)]
pub struct ProfilePoint {
    pub run: PerfRun,
    pub sample: ProfileSample,
}

/// How much one source, platform and profile has recorded.
#[derive(Clone, Debug, PartialEq)]
pub struct SeriesCount {
    pub source: String,
    pub platform: String,
    pub profile: String,
    pub metrics: i64,
    pub runs: i64,
}

/// A journey that has runs on a platform.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct JourneyKey {
    pub platform: String,
    pub journey: String,
}

#[async_trait::async_trait]
pub trait PerfWriter: Send + Sync {
    /// Stores the report; a report for the same run id replaces the earlier one.
    async fn write(&self, report: &PerfReport) -> Result<(), StoreError>;
    async fn write_regressions(&self, regressions: &[Regression]) -> Result<(), StoreError>;
    /// Drops every run recorded before `cutoff_s` (epoch seconds) with its frames, profile, resources, spans and regressions.
    async fn prune_before(&self, cutoff_s: i64) -> Result<(), StoreError>;
}

#[async_trait::async_trait]
pub trait PerfReader: Send + Sync {
    async fn report(&self, perf_run_id: &str) -> Result<Option<PerfReport>, StoreError>;
    /// The newest runs of a journey on a platform, newest first; a `limit` of 0 reads them all.
    async fn recent(&self, platform: &str, journey: &str, limit: u64) -> Result<Vec<PerfRun>, StoreError>;
    async fn regressions(&self, perf_run_id: &str) -> Result<Vec<Regression>, StoreError>;
    /// The newest earlier run measured the same way (platform, journey, journey version, source and profile): what a run is compared to.
    async fn baseline(&self, run: &PerfRun) -> Result<Option<PerfReport>, StoreError>;
    /// Frame metrics newest first; the trend of a metric over the last runs of a journey.
    async fn metric_trend(&self, query: &FrameQuery) -> Result<Vec<MetricPoint>, StoreError>;
    /// The profile summaries (`component` empty) of the runs on `platform`, newest first.
    async fn profile_summaries(&self, platform: &str, limit: u64) -> Result<Vec<ProfilePoint>, StoreError>;
    /// Every report, or the reports of the runs measured at one `source`; what a copy to another database reads.
    async fn reports(&self, source: Option<&str>) -> Result<Vec<PerfReport>, StoreError>;
    /// Every (platform, journey) that has a run, in name order.
    async fn journeys(&self) -> Result<Vec<JourneyKey>, StoreError>;
    async fn series_counts(&self) -> Result<Vec<SeriesCount>, StoreError>;
    /// The CI run ids that already have a run on `platform`, so an importer skips them.
    async fn ci_run_ids(&self, platform: &str) -> Result<Vec<String>, StoreError>;
}
