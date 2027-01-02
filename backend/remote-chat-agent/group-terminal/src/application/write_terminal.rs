use super::refusal::Refusal;
use super::terminals::Terminals;
use agent_api_terminal::{WriteParams, Written};
use std::sync::Arc;
use use_case::{Handler, Message};

/// Types `data` into the shell.
pub struct WriteTerminal(pub WriteParams);

impl Message for WriteTerminal {
    type Output = Written;
    type Error = Refusal;
}

pub struct WriteTerminalHandler {
    terminals: Arc<Terminals>,
}

impl WriteTerminalHandler {
    pub fn new(terminals: Arc<Terminals>) -> Self {
        Self { terminals }
    }
}

impl Handler<WriteTerminal> for WriteTerminalHandler {
    async fn handle(&self, WriteTerminal(p): WriteTerminal) -> Result<Written, Refusal> {
        let term = self.terminals.find(&p.session).await?;
        self.terminals.send(&term, &p.data).await
    }
}
