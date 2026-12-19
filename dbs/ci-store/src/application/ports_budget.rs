use crate::application::ports::StoreError;
use crate::domain::budget::CacheVerdict;

#[async_trait::async_trait]
pub trait CacheBudget: Send + Sync {
    /// Stores each provider's verdict, replacing the one it had; a provider not named keeps its last.
    async fn publish_verdicts(&self, verdicts: &[CacheVerdict]) -> Result<(), StoreError>;

    /// Every stored verdict.
    async fn verdicts(&self) -> Result<Vec<CacheVerdict>, StoreError>;
}

#[async_trait::async_trait]
pub trait Retention: Send + Sync {
    /// Drops what a shared copy does not keep: every command line, and every row older than `days` before the newest job or Nx task (a run is kept while a job or a task of it is).
    async fn prune(&self, days: i64) -> Result<(), StoreError>;
}
