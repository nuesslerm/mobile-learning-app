use crate::application::ports::{PerfReader, PerfWriter, StoreError};

/// Every port of the store over one open database file.
#[async_trait::async_trait]
pub trait PerfStore: PerfWriter + PerfReader {
    /// Closes the file, leaving it a plain SQLite file other tools may copy or seal.
    async fn close(self: Box<Self>) -> Result<(), StoreError>;
}
