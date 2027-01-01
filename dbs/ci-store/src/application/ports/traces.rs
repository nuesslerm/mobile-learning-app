use crate::application::ports::StoreError;
use crate::domain::traces::{CiScreenTiming, CiUseCase};

#[async_trait::async_trait]
pub trait TracesWriter: Send + Sync {
    /// Stores what a job's spans say, in place of what the job stored before.
    async fn record_traces(&self, use_cases: &[CiUseCase], screens: &[CiScreenTiming]) -> Result<(), StoreError>;
}

#[async_trait::async_trait]
pub trait TracesReader: Send + Sync {
    /// The rows of the newest `runs` runs that have any.
    async fn newest_traces(&self, runs: usize) -> Result<(Vec<CiUseCase>, Vec<CiScreenTiming>), StoreError>;
}
