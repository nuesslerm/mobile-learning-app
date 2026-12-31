use std::sync::Arc;
use super::staging::sweep;
use super::{off_thread, Runs};
use use_case::{Handler, Message};

/// Removes the kept directories of sessions older than their time. A timer asks for it as well as every run, so an idle service lets go of the
/// disk too.
pub struct SweepSessions;

impl Message for SweepSessions {
    type Output = ();
    type Error = String;
}

pub struct SweepSessionsHandler {
    runs: Arc<Runs>,
}

impl SweepSessionsHandler {
    pub fn new(runs: Arc<Runs>) -> Self {
        Self { runs }
    }
}

impl Handler<SweepSessions> for SweepSessionsHandler {
    async fn handle(&self, SweepSessions: SweepSessions) -> Result<(), String> {
        let runs = Arc::clone(&self.runs);
        off_thread(move || sweep(runs.files.as_ref(), &runs.settings())).await
    }
}
