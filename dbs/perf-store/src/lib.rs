//! App performance as data: frames, profile, device resources, traces and regressions. `domain` and `application` are pure; `infrastructure` is the SeaORM adapter.
pub mod application;
pub mod domain;
pub mod infrastructure;

/// Opens (creating when absent) the database file at `path`, its tables made, and answers every port of the store.
pub async fn open(path: &std::path::Path) -> Result<std::sync::Arc<dyn application::ports::PerfStore>, application::ports::StoreError> {
    Ok(std::sync::Arc::new(infrastructure::repo::SqlitePerfStore::open_file(path).await?))
}
