//! The rows of the store as plain data: no I/O, no database types.
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CiRun {
    pub run_id: String,
    pub workflow: Option<String>,
    pub wall_s: Option<f64>,
    pub runner_s: Option<f64>,
    pub peak_jobs: Option<i64>,
    pub avg_jobs: Option<f64>,
    pub queue_s_total: Option<f64>,
    pub queue_s_max: Option<f64>,
    pub jobs: Option<i64>,
    pub critical_path_job: Option<String>,
    pub critical_path_s: Option<f64>,
    pub parallel_efficiency: Option<f64>,
    /// The earlier run of the same workflow a dashboard suggestion compares this one to, and the one-sentence suggestion.
    pub baseline_run_id: Option<String>,
    pub suggestion: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CiJob {
    pub run_id: String,
    /// The area of a run that holds several (`cli_core`); empty for a run of one.
    #[serde(default)]
    pub area: String,
    pub job: String,
    pub sha: String,
    pub ts: i64,
    pub kind: String,
    pub secs: i64,
    pub queued: i64,
    pub conclusion: Option<String>,
    pub started: Option<i64>,
    pub group_key: Option<String>,
    pub step: Option<String>,
    pub excerpt: Option<String>,
    pub queued_s: Option<i64>,
    pub runner: Option<String>,
    pub workflow: Option<String>,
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

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CiStep {
    pub run_id: String,
    pub job: String,
    pub step_no: i64,
    pub step: Option<String>,
    pub started: Option<i64>,
    pub completed: Option<i64>,
    pub duration_s: Option<f64>,
    pub conclusion: Option<String>,
    pub idle_s: Option<f64>,
    pub saturated_s: Option<f64>,
    pub iowait_avg: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CiCommand {
    pub run_id: String,
    pub job: String,
    pub step_no: i64,
    pub seq: i64,
    pub parent_step: String,
    pub command: String,
    pub category: String,
    pub subcategory: String,
    pub source: String,
    pub started_ms: Option<i64>,
    pub ended_ms: Option<i64>,
    pub duration_ms: i64,
    pub outcome: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CiTask {
    pub run_id: String,
    #[serde(default)]
    pub area: String,
    pub task: String,
    pub hash: String,
    pub sha: String,
    pub ts: i64,
    pub job: String,
    pub outcome: String,
    pub ms: i64,
    pub passed: i64,
    pub started_ms: Option<i64>,
    pub ended_ms: Option<i64>,
    pub cpu_s: Option<f64>,
    pub workflow: Option<String>,
    pub gh_job: Option<String>,
    pub cache_stage: Option<String>,
    pub attempt: Option<String>,
    pub restored_key: Option<String>,
    pub dir_has_hash: Option<i64>,
    pub db_has_hash: Option<i64>,
    pub miss_reason: Option<String>,
    pub miss_detail: Option<String>,
    pub cores_used: Option<f64>,
    pub concurrent: Option<i64>,
    pub cpu_avg: Option<f64>,
    pub mem_peak_mb: Option<f64>,
    /// The shard job the task ran in (`rust-flow 16/29`); absent on rows stored before 0.6.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub shard: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CiCacheEvent {
    pub run_id: String,
    pub ts: i64,
    pub attempt: Option<String>,
    pub workflow: Option<String>,
    pub job: String,
    pub stage: String,
    pub shard: String,
    pub layer: String,
    pub phase: String,
    pub key_requested: Option<String>,
    pub key_matched: Option<String>,
    pub match_kind: String,
    pub size_bytes: Option<i64>,
    pub duration_ms: Option<i64>,
    pub outcome: String,
    pub reason: Option<String>,
    pub entries: Option<i64>,
    pub db_rows: Option<i64>,
    pub wal_bytes: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CiUnit {
    pub run_id: String,
    pub job: String,
    pub stage: String,
    pub unit: String,
    pub started_ms: i64,
    pub ended_ms: Option<i64>,
    pub ms: Option<i64>,
    pub outcome: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CiTest {
    pub run_id: String,
    pub job: String,
    pub stage: String,
    pub unit: String,
    pub suite: String,
    pub test: String,
    pub ms: i64,
    pub outcome: String,
    pub basis: String,
    /// What a failed test's runner printed: the message, where it failed (`file:line`) and the first lines of its stack.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub failure: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub location: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub stack: Option<String>,
}

/// One step of a test (an e2e script's `run_flow` part): when it started after the test did, how long it took and how it ended (`ok` or `error`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CiTestStep {
    pub run_id: String,
    pub job: String,
    pub stage: String,
    pub unit: String,
    pub suite: String,
    pub test: String,
    pub idx: i64,
    pub name: String,
    pub t0_ms: i64,
    pub ms: i64,
    pub outcome: String,
}

/// What one test binary or runner counted in one unit of a run, fast tests included (`CI_TEST` keeps only the slow and failed ones); `ms` is the binary's own time when it printed one.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CiTestTotal {
    pub run_id: String,
    pub job: String,
    pub stage: String,
    pub unit: String,
    pub suite: String,
    pub passed: i64,
    pub failed: i64,
    pub skipped: i64,
    pub ms: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CiConcurrency {
    pub run_id: String,
    pub phase: String,
    pub ts: i64,
    pub workflow: String,
    pub busy: i64,
    pub queued: i64,
    pub runs_active: i64,
    pub cap: i64,
    pub headroom: i64,
}

/// One reading of a job's runner sampler (about every 5 s): `t` in epoch seconds, `cpu` and `iowait_pct` in percent, `psi_*` the pressure stall percentages.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CiSample {
    pub run_id: String,
    /// The Actions display name of the job (`rust-flow 16/29`).
    pub job: String,
    pub t: i64,
    pub cpu: f64,
    pub mem_used_mb: f64,
    pub mem_total_mb: Option<f64>,
    pub iowait_pct: Option<f64>,
    pub load1: Option<f64>,
    pub swap_used_mb: Option<f64>,
    pub psi_cpu: Option<f64>,
    pub psi_mem: Option<f64>,
    pub psi_io: Option<f64>,
    pub procs_running: Option<i64>,
    pub read_kb: Option<i64>,
    pub write_kb: Option<i64>,
}

/// What the job's samples say about one task that ran; it completes the task's own row.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CiTaskResources {
    pub run_id: String,
    pub task: String,
    pub hash: String,
    pub cores_used: f64,
    pub concurrent: i64,
    pub cpu_avg: Option<f64>,
    pub mem_peak_mb: Option<f64>,
}

/// Why a task that ran did not replay, as classified from the history.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CiMissReason {
    pub run_id: String,
    pub task: String,
    pub hash: String,
    pub reason: String,
    pub detail: String,
}

/// One job's tasks over the last runs: how many replayed, and of those that ran, how many had a hash no earlier run executed and how many one an earlier run had executed and passed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CiJobHitRate {
    pub job: String,
    pub tasks: i64,
    pub replayed: i64,
    pub new_hash: i64,
    pub seen_before: i64,
}
