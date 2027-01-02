//! CI pipeline metrics as data: runs, jobs, steps, tasks, cache events and tests.
pub mod application;
pub mod domain;
pub mod infrastructure;

/// Opens (creating when absent) the database file at `path`, its tables made, and answers every port of the store.
pub async fn open(path: &std::path::Path) -> Result<std::sync::Arc<dyn application::ports::CiStore>, application::ports::StoreError> {
    Ok(std::sync::Arc::new(infrastructure::repo::SqliteCiStore::open(path).await?))
}
