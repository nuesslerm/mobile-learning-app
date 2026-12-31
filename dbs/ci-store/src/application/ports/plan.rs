use crate::application::ports::StoreError;
use crate::domain::plan::CiPlanRows;

#[async_trait::async_trait]
pub trait PlanWriter: Send + Sync {
    /// Stores a run's plan, replacing the one it had: a run attempted again is planned again.
    async fn record_plan(&self, plan: &CiPlanRows) -> Result<(), StoreError>;
}

#[async_trait::async_trait]
pub trait PlanReader: Send + Sync {
    /// The plan of one run, jobs and targets by name; `None` when none is stored.
    async fn plan(&self, run_id: &str) -> Result<Option<CiPlanRows>, StoreError>;
}
