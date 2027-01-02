//! What the store answers about one run.
use super::records::{FrameSeries, MetricSeries, PerfRun, ProfileSample, ResourceSummary, Span};

/// Everything one journey run measured.
#[derive(Clone, Debug, PartialEq)]
pub struct PerfReport {
    pub run: PerfRun,
    pub frames: Option<FrameSeries>,
    pub profile: Vec<ProfileSample>,
    pub resources: Option<ResourceSummary>,
    pub spans: Vec<Span>,
}

/// One metric of one run, as a point of its trend.
#[derive(Clone, Debug, PartialEq)]
pub struct MetricPoint {
    pub run: PerfRun,
    pub metric: MetricSeries,
}
