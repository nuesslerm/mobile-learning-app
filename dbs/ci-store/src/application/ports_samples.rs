use crate::application::ports::StoreError;
use crate::domain::records::CiSample;

#[async_trait::async_trait]
pub trait SamplesWriter: Send + Sync {
    /// Stores sampler readings; a reading already stored for the same run, job and second keeps its values.
    async fn record_samples(&self, rows: &[CiSample]) -> Result<(), StoreError>;
}

#[async_trait::async_trait]
pub trait SamplesReader: Send + Sync {
    /// The readings of one run by job, oldest first.
    async fn samples_of_run(&self, run_id: &str) -> Result<Vec<CiSample>, StoreError>;
}
