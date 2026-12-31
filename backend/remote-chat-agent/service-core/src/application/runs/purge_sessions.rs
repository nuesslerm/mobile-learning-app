use std::sync::Arc;
use super::staging::purge;
use super::{off_thread, Runs};
use use_case::{Handler, Message};

/// Drops every kept directory `caller` made, and says how many: a test that is done with its sessions says so instead of waiting for the
/// expiry. An empty or unknown caller drops nothing.
pub struct PurgeSessions {
    pub caller: String,
}

impl Message for PurgeSessions {
    type Output = usize;
    type Error = String;
}

pub struct PurgeSessionsHandler {
    runs: Arc<Runs>,
}

impl PurgeSessionsHandler {
    pub fn new(runs: Arc<Runs>) -> Self {
        Self { runs }
    }
}

impl Handler<PurgeSessions> for PurgeSessionsHandler {
    async fn handle(&self, PurgeSessions { caller }: PurgeSessions) -> Result<usize, String> {
        let runs = Arc::clone(&self.runs);
        off_thread(move || purge(runs.files.as_ref(), &runs.settings(), &caller)).await
    }
}
