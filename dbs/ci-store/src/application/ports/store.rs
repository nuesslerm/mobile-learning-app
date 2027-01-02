use crate::application::ports::{CiReader, CiWriter, StoreError};
use crate::application::ports::budget::{CacheBudget, Retention};
use crate::application::ports::file::StoreFile;
use crate::application::ports::insight::CiInsightReader;
use crate::application::ports::jobs::{CiJobReader, CiJobWriter};
use crate::application::ports::metrics::{MetricsReader, MetricsWriter};
use crate::application::ports::plan::{PlanReader, PlanWriter};
use crate::application::ports::runners::RunnerReport;
use crate::application::ports::samples::{SamplesReader, SamplesWriter};
use crate::application::ports::traces::{TracesReader, TracesWriter};
use crate::application::ports::units::{UnitsReader, UnitsWriter};

/// Every port of the store over one open database file.
#[async_trait::async_trait]
pub trait CiStore: CiWriter + CiReader + CiJobWriter + CiJobReader + UnitsWriter + UnitsReader + MetricsWriter + MetricsReader + CiInsightReader + CacheBudget + Retention + SamplesWriter + SamplesReader + RunnerReport + PlanWriter + PlanReader + TracesWriter + TracesReader + StoreFile {
    /// Closes the file, leaving it a plain SQLite file other tools may copy or seal.
    async fn close(&self) -> Result<(), StoreError>;
}
