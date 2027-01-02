//! What a run decided before its jobs started: which targets run and why, and how they were grouped into jobs.
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The settings one run was planned with.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CiPlan {
    pub run_id: String,
    pub sha: String,
    /// Epoch seconds.
    pub ts: i64,
    /// The work one job may carry and how many jobs may run at once.
    pub work_s: i64,
    pub at_once: i64,
    /// The price of a target no run has measured.
    pub unmeasured_s: i64,
    /// Why no earlier pass was looked up; `None` when the cache answered.
    pub cache_off: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CiPlanJob {
    pub run_id: String,
    pub job: String,
    pub job_group: String,
    pub tools: Vec<String>,
    /// What the job was expected to take after setup, and the part of it that installs its tools.
    pub seconds: i64,
    pub install_s: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CiPlanTarget {
    pub run_id: String,
    pub target: String,
    pub hash: String,
    pub suite: String,
    /// The job it was given to; `None` when it did not run.
    pub job: Option<String>,
    /// `run`, `saved` (an earlier pass had the same inputs) or `elsewhere` (no job has the machine it needs).
    pub decision: String,
    pub why: String,
    /// The files it reads that changed since it last ran: the first of them, and how many there are.
    pub changed: Vec<String>,
    pub changed_count: i64,
    /// The expected seconds, and whether an earlier run measured them.
    pub seconds: Option<i64>,
    pub measured: bool,
    /// It runs even with a saved pass.
    pub fresh: bool,
}

/// One run's plan. A run planned before the store kept plans has none.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CiPlanRows {
    pub plan: CiPlan,
    pub jobs: Vec<CiPlanJob>,
    pub targets: Vec<CiPlanTarget>,
}
