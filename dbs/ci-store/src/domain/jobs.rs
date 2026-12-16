//! What the sampler measured of one job and of one step: it completes their rows, which the CI provider's own numbers made.
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CiJobResources {
    pub run_id: String,
    pub job: String,
    pub area: String,
    pub workflow: Option<String>,
    pub runner: Option<String>,
    pub cores: Option<i64>,
    pub samples: Option<i64>,
    pub cpu_avg: Option<f64>,
    pub cpu_p95: Option<f64>,
    pub cpu_max: Option<f64>,
    pub iowait_avg: Option<f64>,
    pub mem_avg_mb: Option<f64>,
    pub mem_peak_mb: Option<f64>,
    pub mem_total_mb: Option<f64>,
    pub swap_peak_mb: Option<f64>,
    pub load1_max: Option<f64>,
    pub psi_cpu_max: Option<f64>,
    pub psi_mem_max: Option<f64>,
    pub psi_io_max: Option<f64>,
    pub read_mb: Option<f64>,
    pub write_mb: Option<f64>,
    pub duration_s: Option<f64>,
    pub idle_s: Option<f64>,
    pub saturated_s: Option<f64>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CiStepResources {
    pub run_id: String,
    pub job: String,
    pub step_no: i64,
    pub step: Option<String>,
    pub duration_s: f64,
    pub idle_s: f64,
    pub saturated_s: f64,
    pub iowait_avg: f64,
}
