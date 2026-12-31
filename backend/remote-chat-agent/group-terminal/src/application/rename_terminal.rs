use super::refusal::Refusal;
use super::terminals::Terminals;
use agent_api_terminal::{RenameParams, TerminalInfo};
use std::sync::Arc;
use use_case::{Handler, Message};

/// Gives the terminal another title.
pub struct RenameTerminal(pub RenameParams);

impl Message for RenameTerminal {
    type Output = TerminalInfo;
    type Error = Refusal;
}

pub struct RenameTerminalHandler {
    terminals: Arc<Terminals>,
}

impl RenameTerminalHandler {
    pub fn new(terminals: Arc<Terminals>) -> Self {
        Self { terminals }
    }
}

impl Handler<RenameTerminal> for RenameTerminalHandler {
    async fn handle(&self, RenameTerminal(p): RenameTerminal) -> Result<TerminalInfo, Refusal> {
        let term = self.terminals.find(&p.session).await?;
        term.changed(|s| s.title = p.title);
        Ok(term.info())
    }
}
