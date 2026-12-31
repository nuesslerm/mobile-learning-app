use super::refusal::Refusal;
use super::terminals::Terminals;
use agent_api_terminal::{Done, Session, Status};
use std::sync::Arc;
use use_case::{Handler, Message};

const FORM_FEED: &str = "\u{c}";

/// Drops the kept output and asks a running shell to draw its prompt again.
pub struct ClearTerminal(pub Session);

impl Message for ClearTerminal {
    type Output = Done;
    type Error = Refusal;
}

pub struct ClearTerminalHandler {
    terminals: Arc<Terminals>,
}

impl ClearTerminalHandler {
    pub fn new(terminals: Arc<Terminals>) -> Self {
        Self { terminals }
    }
}

impl Handler<ClearTerminal> for ClearTerminalHandler {
    async fn handle(&self, ClearTerminal(p): ClearTerminal) -> Result<Done, Refusal> {
        let term = self.terminals.find(&p).await?;
        term.clear();
        if term.state().status == Status::Running {
            self.terminals.send(&term, FORM_FEED).await?;
        }
        Ok(Done { workspace: p.workspace, terminal: p.terminal })
    }
}
