use crate::application::ports::StoreError;
use crate::domain::records::{CiConcurrency, CiTest, CiTestStep, CiTestTotal, CiUnit};
use crate::domain::rows::{HealthReport, TestResult, WfUsage};

/// Writes of the shard runner's units and tests, the runner-concurrency readings and the generic row tables.
#[async_trait::async_trait]
pub trait UnitsWriter: Send + Sync {
    /// Stores unit spans. A span ends the stored `running` row of its unit and adds its time to an ended one (a unit a stage's second call runs again is the sum of both).
    /// The `running` rows of the stages that ended spans name, which nothing replaced, are dropped.
    async fn record_unit_spans(&self, spans: &[CiUnit]) -> Result<(), StoreError>;
    /// Drops the `running` rows of one stage of one job: the run ended and left nothing to replace them.
    async fn clear_running_units(&self, run_id: &str, job: &str, stage: &str) -> Result<(), StoreError>;
    /// Stores tests; a stored test of the same run, job, stage, unit and suite is replaced.
    async fn replace_tests(&self, tests: &[CiTest]) -> Result<(), StoreError>;
    /// Stores the steps of tests; the stored steps of a test that `steps` names are replaced by the new ones.
    async fn replace_test_steps(&self, steps: &[CiTestStep]) -> Result<(), StoreError>;
    /// Stores what test binaries counted; a stored count of the same run, job, stage, unit and suite is replaced.
    async fn replace_test_totals(&self, totals: &[CiTestTotal]) -> Result<(), StoreError>;
    /// Stores readings; a reading already stored keeps its values.
    async fn record_concurrency(&self, rows: &[CiConcurrency]) -> Result<(), StoreError>;
    /// Each row is stored once by its key; a row whose key is stored keeps the first.
    async fn record_test_result(&self, row: &TestResult) -> Result<(), StoreError>;
    async fn record_wf_usage(&self, row: &WfUsage) -> Result<(), StoreError>;
    async fn record_health_report(&self, row: &HealthReport) -> Result<(), StoreError>;
}

#[async_trait::async_trait]
pub trait UnitsReader: Send + Sync {
    /// The units of one run, or of every run, ordered by stage and unit.
    async fn units(&self, run_id: Option<&str>) -> Result<Vec<CiUnit>, StoreError>;
    /// The units that have not ended, oldest start first.
    async fn running_units(&self) -> Result<Vec<CiUnit>, StoreError>;
    /// The failed tests of one stage of one job.
    async fn failed_tests(&self, run_id: &str, job: &str, stage: &str) -> Result<Vec<CiTest>, StoreError>;
    /// The tests, their steps and the binaries' counts of these runs.
    async fn tests_of(&self, run_ids: &[String]) -> Result<Vec<CiTest>, StoreError>;
    async fn test_steps_of(&self, run_ids: &[String]) -> Result<Vec<CiTestStep>, StoreError>;
    async fn test_totals_of(&self, run_ids: &[String]) -> Result<Vec<CiTestTotal>, StoreError>;
    /// Every reading, oldest first.
    async fn concurrency(&self) -> Result<Vec<CiConcurrency>, StoreError>;
}
