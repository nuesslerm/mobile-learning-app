use crate::application::ports::StoreError;
use crate::domain::records::{CiJob, CiSample, CiStep, CiTask, CiUnit};

/// The rows the runner dashboard draws one run from: each job with its sampler columns, its steps, units, Nx tasks (with their shard job) and sampler readings.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RunnerRows {
    pub jobs: Vec<CiJob>,
    pub steps: Vec<CiStep>,
    pub units: Vec<CiUnit>,
    pub tasks: Vec<CiTask>,
    pub samples: Vec<CiSample>,
}

#[async_trait::async_trait]
pub trait RunnerReport: Send + Sync {
    /// The rows of one run only: jobs by name, steps by job and number, units by job and start, tasks by start, samples by job and time; empty when the run is not stored.
    async fn runner_rows(&self, run_id: &str) -> Result<RunnerRows, StoreError>;
}
