use serde_json::Value;

use crate::application::ports::StoreError;

/// What the CI dashboard shows of the newest runs: each section is rows keyed by the names the dashboard document uses.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CiDashboard {
    pub runs: Vec<Value>,
    pub jobs: Vec<Value>,
    pub cache_layers: Vec<Value>,
    pub nx_misses: Vec<Value>,
    pub slow_steps: Vec<Value>,
    pub commands: Vec<Value>,
    pub nx_tasks: Vec<Value>,
    pub tests: Vec<Value>,
    pub suggestions: Vec<Value>,
}

/// Reads shaped for one consumer each (the dashboard, the CI comment, the shard weights): aggregates and joins over the CI tables, as JSON rows keyed by their aliases.
#[async_trait::async_trait]
pub trait CiInsightReader: Send + Sync {
    async fn dashboard(&self) -> Result<CiDashboard, StoreError>;
    /// The newest 300 runs' timings, newest first, as `runId`, `workflow`, `wallSeconds`, `runnerSeconds`, `queueSeconds`.
    async fn run_evidence(&self) -> Result<Vec<Value>, StoreError>;
    /// Whether the run has a suggestion stored.
    async fn run_has_suggestion(&self, run_id: &str) -> Result<bool, StoreError>;
    /// Runs of a merged workflow in which no job failed, was cancelled or lacks a conclusion, newest first: `run`, `workflow`, `wall`, `critical`, `queue`, `ts`.
    async fn successful_runs(&self) -> Result<Vec<Value>, StoreError>;
    /// The jobs of these runs that took time and were not skipped: `run`, `job`, `secs`.
    async fn job_seconds(&self, run_ids: &[String]) -> Result<Vec<Value>, StoreError>;
    /// Every run with its workflow, first timestamp and sha: `run`, `workflow`, `ts`, `sha`.
    async fn run_workflows(&self) -> Result<Vec<Value>, StoreError>;
    /// The parallelism profile of one run, none when the run is not stored.
    async fn run_profile(&self, run_id: &str) -> Result<Vec<Value>, StoreError>;
    /// The sampler columns of the jobs of one run that were sampled, by job.
    async fn job_resources(&self, run_id: &str) -> Result<Vec<Value>, StoreError>;
    /// The steps of one run by job and number: `job`, `no`, `step`, `started`, `completed`, `secs`, `conclusion`.
    async fn step_timings(&self, run_id: &str) -> Result<Vec<Value>, StoreError>;
    /// The steps of one run the sampler measured, by job and number.
    async fn step_resources(&self, run_id: &str) -> Result<Vec<Value>, StoreError>;
    /// The steps of these runs that have a duration: `run`, `step`, `secs`.
    async fn step_durations(&self, run_ids: &[String]) -> Result<Vec<Value>, StoreError>;
    /// The units that ran, as `RUN_ID`, `STAGE`, `UNIT`, `MS`.
    async fn ran_units(&self) -> Result<Vec<Value>, StoreError>;
    /// The run of the unit that started last.
    async fn latest_unit_run(&self) -> Result<Option<String>, StoreError>;
    /// The names of the jobs of one run.
    async fn job_names(&self, run_id: &str) -> Result<Vec<String>, StoreError>;
}
