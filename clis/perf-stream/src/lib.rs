//! `domain` is pure (the sample model and its summary); `infrastructure` holds the store and the HTTP server.
pub mod domain;
pub mod infrastructure;

use std::path::PathBuf;
use std::sync::Arc;

/// `wf perf stream`: serve the feed (and the built dashboard when `site` is given) until the process is stopped.
pub fn run(addr: &str, log: Option<PathBuf>, site: Option<PathBuf>) -> Result<(), String> {
    let store = Arc::new(infrastructure::store::LogStore::new(log.as_deref())?);
    infrastructure::server::serve(addr, store, site)
}
