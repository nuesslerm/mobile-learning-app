//! The rows of the store as plain data: no I/O, no database types.
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PerfRun {
    pub id: String,
    pub ci_run_id: String,
    pub job: String,
    pub journey: String,
    pub platform: String,
    pub device: String,
    pub skin: Option<String>,
    pub app_sha: String,
    pub boot_ms: Option<i64>,
    pub outcome: String,
    pub recorded_at: i64,
    /// The version of the journey script; runs compare only within one version.
    pub journey_version: i64,
    /// `ci` for a hosted run, `local` for one measured on a developer machine.
    pub source: String,
    /// The device profile the run was measured on (a trend never mixes profiles).
    pub profile: String,
    pub build_id: Option<String>,
}

/// One named measurement of a frame run with all its samples (`android.frameP95Ms`, `ios.hitches`, ...).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct MetricSeries {
    pub name: String,
    pub unit: String,
    pub median: f64,
    pub min: f64,
    pub max: f64,
    pub samples: Vec<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct FrameSeries {
    pub perf_run_id: String,
    pub frames: i64,
    pub janky_frames: i64,
    pub janky_pct: f64,
    pub p50_ms: f64,
    pub p95_ms: f64,
    pub p99_ms: f64,
    pub loop_growth_bytes: Option<i64>,
    /// Every measurement the run reported, the typed fields above being the common ones lifted out.
    pub metrics: Vec<MetricSeries>,
    /// The memory samples of each loop as the JSON the benchmark wrote.
    pub memory_json: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ProfileSample {
    pub perf_run_id: String,
    pub screen: String,
    pub interaction: String,
    pub component: String,
    pub commits: i64,
    pub renders: i64,
    pub actual_ms: Option<f64>,
    pub max_commits: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ResourceSummary {
    pub perf_run_id: String,
    pub guest_ram_mb: Option<i64>,
    pub cores: Option<i64>,
    pub cpu_avg: Option<f64>,
    pub cpu_p95: Option<f64>,
    pub cpu_max: Option<f64>,
    pub cpu_seconds: Option<f64>,
    pub mem_avg_mb: Option<f64>,
    pub mem_peak_mb: Option<f64>,
    pub swap_peak_mb: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Span {
    pub perf_run_id: String,
    pub span_id: String,
    pub parent_id: Option<String>,
    pub name: String,
    pub kind: String,
    pub start_ms: i64,
    pub duration_ms: i64,
    pub attrs_json: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Regression {
    pub perf_run_id: String,
    pub metric: String,
    pub baseline_perf_run_id: String,
    pub baseline: f64,
    pub value: f64,
    pub delta_pct: f64,
    pub verdict: String,
}
