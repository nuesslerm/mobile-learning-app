use crate::application::ports::{CiReader, CiWriter, StoreError};
use crate::application::ports_budget::{CacheBudget, Retention};
use crate::application::ports_file::StoreFile;
use crate::application::ports_insight::CiInsightReader;
use crate::application::ports_jobs::{CiJobReader, CiJobWriter};
use crate::application::ports_metrics::{MetricsReader, MetricsWriter};
use crate::application::ports_plan::{PlanReader, PlanWriter};
use crate::application::ports_runners::RunnerReport;
use crate::application::ports_samples::{SamplesReader, SamplesWriter};
use crate::application::ports_units::{UnitsReader, UnitsWriter};

/// Every port of the store over one open database file.
#[async_trait::async_trait]
pub trait CiStore: CiWriter + CiReader + CiJobWriter + CiJobReader + UnitsWriter + UnitsReader + MetricsWriter + MetricsReader + CiInsightReader + CacheBudget + Retention + SamplesWriter + SamplesReader + RunnerReport + PlanWriter + PlanReader + StoreFile {
    /// Closes the file, leaving it a plain SQLite file other tools may copy or seal.
    async fn close(self: Box<Self>) -> Result<(), StoreError>;
}
