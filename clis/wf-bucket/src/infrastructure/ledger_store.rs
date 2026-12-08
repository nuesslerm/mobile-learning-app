//! The bridge from this crate's synchronous callers to the `ci-store` ports: each call opens the ledger file the caller names on its own current-thread runtime and closes it
//! again, so the file is a plain SQLite file whenever another tool (rusqlite, the sealing) touches it.
use ci_store::application::ports::StoreError;
use ci_store::infrastructure::repo::SqliteCiStore;
use std::path::Path;

fn failed(e: impl std::fmt::Display) -> String {
    format!("ci database: {e}")
}

/// Runs `job` against the store of the ledger file at `path` (made, with its tables, when absent).
pub fn with_store<T>(path: &Path, job: impl AsyncFnOnce(&SqliteCiStore) -> Result<T, StoreError>) -> Result<T, String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(failed)?;
    runtime.block_on(async {
        let store = SqliteCiStore::open(path).await.map_err(failed)?;
        let out = job(&store).await.map_err(failed);
        store.close().await.map_err(failed)?;
        out
    })
}

/// Makes the store's tables in the ledger file at `path`.
pub fn migrate(path: &Path) -> Result<(), String> {
    with_store(path, async |_| Ok(()))
}
