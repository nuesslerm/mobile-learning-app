use super::live::LiveSessions;
use super::ports::Linker;
use crate::domain::{ExecEvent, TurnRequest};
use std::sync::Arc;
use tokio::sync::mpsc;
use use_case::{Handler, Message};

/// Runs a turn on its thread, in the session of its CLI. A refusal comes before anything ran.
pub struct RunTurn {
    pub workspace: String,
    pub linker: Arc<dyn Linker>,
    pub request: TurnRequest,
}

impl Message for RunTurn {
    /// What the CLI does, ending with `Done`, or with `Error` and the end of the stream.
    type Output = mpsc::Receiver<ExecEvent>;
    type Error = String;
}

pub struct RunTurnHandler {
    live: LiveSessions,
}

impl RunTurnHandler {
    pub fn new(live: LiveSessions) -> Self {
        Self { live }
    }
}

impl Handler<RunTurn> for RunTurnHandler {
    async fn handle(&self, RunTurn { workspace, linker, request }: RunTurn) -> Result<mpsc::Receiver<ExecEvent>, String> {
        self.live.of(&request.instance_id)?.turn(&workspace, linker.as_ref(), &request).await
    }
}
