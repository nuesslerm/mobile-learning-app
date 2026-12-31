use super::refusal::Refusal;
use super::terminals::Terminals;
use agent_api_terminal::{Done, Session};
use std::sync::Arc;
use use_case::{Handler, Message};

/// Ends the shell and forgets the terminal.
pub struct CloseTerminal(pub Session);

impl Message for CloseTerminal {
    type Output = Done;
    type Error = Refusal;
}

pub struct CloseTerminalHandler {
    terminals: Arc<Terminals>,
}

impl CloseTerminalHandler {
    pub fn new(terminals: Arc<Terminals>) -> Self {
        Self { terminals }
    }
}

impl Handler<CloseTerminal> for CloseTerminalHandler {
    async fn handle(&self, CloseTerminal(p): CloseTerminal) -> Result<Done, Refusal> {
        let term = self.terminals.find(&p).await?;
        self.terminals.close(self.terminals.channel(&term.workspace)?.as_ref(), &term).await?;
        Ok(Done { workspace: p.workspace, terminal: p.terminal })
    }
}
