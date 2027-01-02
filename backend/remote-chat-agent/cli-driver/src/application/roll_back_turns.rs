use super::live::LiveSessions;
use super::ports::Linker;
use std::path::PathBuf;
use std::sync::Arc;
use use_case::{Handler, Message};

/// Takes the last turns back from the Codex conversation of a thread.
pub struct RollBackTurns {
    pub workspace: String,
    pub linker: Arc<dyn Linker>,
    pub cwd: PathBuf,
    pub thread: String,
    pub session: String,
    pub count: usize,
}

impl Message for RollBackTurns {
    type Output = ();
    type Error = String;
}

pub struct RollBackTurnsHandler {
    live: LiveSessions,
}

impl RollBackTurnsHandler {
    pub fn new(live: LiveSessions) -> Self {
        Self { live }
    }
}

impl Handler<RollBackTurns> for RollBackTurnsHandler {
    async fn handle(&self, RollBackTurns { workspace, linker, cwd, thread, session, count }: RollBackTurns) -> Result<(), String> {
        self.live.codex.roll_back(&workspace, linker.as_ref(), &cwd, &thread, &session, count).await
    }
}
