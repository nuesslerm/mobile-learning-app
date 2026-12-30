use std::collections::BTreeMap;
use std::path::Path;

use crate::application::ports::StoreError;

/// The store as one database file: what it takes from another, how small it is, and the questions a person asks it in SQL.
#[async_trait::async_trait]
pub trait StoreFile: Send + Sync {
    /// Adds the rows of the store file at `from`, which gets the current tables first, and answers how many were new. A row whose key is stored keeps the first,
    /// so adding a file twice adds nothing; a run's plan is replaced whole.
    async fn import(&self, from: &Path) -> Result<u64, StoreError>;
    /// How many rows each table of the store holds.
    async fn row_counts(&self) -> Result<BTreeMap<String, u64>, StoreError>;
    /// Hands back the space that dropped rows took.
    async fn compact(&self) -> Result<(), StoreError>;
    /// The rows of one SQL statement a person wrote, as JSON objects. It names a table as it is or by its readable name (`jobs`, `tasks`, `plan_targets`), and cannot write.
    async fn ask(&self, sql: &str) -> Result<Vec<serde_json::Value>, StoreError>;
}
