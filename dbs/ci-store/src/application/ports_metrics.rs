use crate::application::ports::StoreError;
use crate::domain::metrics::CiMetric;

#[async_trait::async_trait]
pub trait MetricsWriter: Send + Sync {
    /// Stores readings; a reading already stored under the same key keeps its value.
    async fn record_metrics(&self, rows: &[CiMetric]) -> Result<(), StoreError>;
}

#[async_trait::async_trait]
pub trait MetricsReader: Send + Sync {
    /// The readings of one run, oldest first.
    async fn metrics_of_run(&self, run_id: &str) -> Result<Vec<CiMetric>, StoreError>;
}
