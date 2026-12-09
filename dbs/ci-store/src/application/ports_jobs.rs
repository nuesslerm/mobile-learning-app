use crate::application::ports::StoreError;
use crate::domain::jobs::{CiJobResources, CiStepResources};
use crate::domain::records::{CiCommand, CiJob, CiRun, CiStep};

/// Writes of the job, step, command and run rows. Jobs and steps get their numbers from two sources (the CI provider and the sampler) that arrive in any order, so each write fills only its own columns.
#[async_trait::async_trait]
pub trait CiJobWriter: Send + Sync {
    /// Stores jobs; a stored job keeps the values it has and gains those it lacked (a row the sampler made first is completed).
    async fn record_jobs(&self, jobs: &[CiJob]) -> Result<(), StoreError>;
    /// Sets the sampler columns of jobs, making the row when the provider's numbers have not arrived yet.
    async fn set_job_resources(&self, rows: &[CiJobResources]) -> Result<(), StoreError>;
    /// Stores steps; a stored step keeps the values it has and gains those it lacked.
    async fn record_steps(&self, steps: &[CiStep]) -> Result<(), StoreError>;
    /// Sets the sampler columns of steps, making the row when the provider's numbers have not arrived yet.
    async fn set_step_resources(&self, rows: &[CiStepResources]) -> Result<(), StoreError>;
    /// Stores commands; a command of the same run, job, step and sequence is replaced.
    async fn record_commands(&self, commands: &[CiCommand]) -> Result<(), StoreError>;
    /// Stores a run's parallelism; a stored run keeps the values it has and gains those it lacked.
    async fn record_run(&self, run: &CiRun) -> Result<(), StoreError>;
    /// Sets the suggestion of a stored run and the baseline run it compares to; a run that has one keeps it.
    async fn set_run_suggestion(&self, run_id: &str, baseline_run_id: &str, suggestion: &str) -> Result<(), StoreError>;
}

#[async_trait::async_trait]
pub trait CiJobReader: Send + Sync {
    /// The jobs of one run, or of every run, by run and job name.
    async fn jobs(&self, run_id: Option<&str>) -> Result<Vec<CiJob>, StoreError>;
    /// The `cold` jobs of the newest `runs` run timestamps, newest first.
    async fn cold_jobs(&self, runs: u64) -> Result<Vec<CiJob>, StoreError>;
    /// The jobs with a concurrency group that started and were still running at or after `since` (epoch seconds).
    async fn group_jobs(&self, since: i64) -> Result<Vec<CiJob>, StoreError>;
    /// The steps of one run by job and number.
    async fn steps(&self, run_id: &str) -> Result<Vec<CiStep>, StoreError>;
    /// The commands of one run by job, step number and sequence.
    async fn commands(&self, run_id: &str) -> Result<Vec<CiCommand>, StoreError>;
    /// The stored run profiles, newest run id first.
    async fn runs(&self) -> Result<Vec<CiRun>, StoreError>;
}
