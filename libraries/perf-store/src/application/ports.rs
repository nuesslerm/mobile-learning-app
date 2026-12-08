use crate::domain::records::{FrameSeries, PerfRun, ProfileSample, Regression, ResourceSummary, Span};

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("{0}")]
    Backend(String),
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

#[async_trait::async_trait]
pub trait PerfWriter: Send + Sync {
    /// Stores the report; a report for the same run id replaces the earlier one.
    async fn write(&self, report: &PerfReport) -> Result<(), StoreError>;
    async fn write_regressions(&self, regressions: &[Regression]) -> Result<(), StoreError>;
}

#[async_trait::async_trait]
pub trait PerfReader: Send + Sync {
    async fn report(&self, perf_run_id: &str) -> Result<Option<PerfReport>, StoreError>;
    /// The newest runs of a journey on a platform, newest first.
    async fn recent(&self, platform: &str, journey: &str, limit: u64) -> Result<Vec<PerfRun>, StoreError>;
    async fn regressions(&self, perf_run_id: &str) -> Result<Vec<Regression>, StoreError>;
}
