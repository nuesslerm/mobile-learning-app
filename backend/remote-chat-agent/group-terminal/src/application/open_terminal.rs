use super::refusal::{invalid, Refusal};
use super::terminals::Shell;
use super::terminals::Terminals;
use agent_api_terminal::{OpenParams, OpenResult, Status};
use std::sync::Arc;
use use_case::{Handler, Message};

/// A running terminal of that name is answered as it is; one that has ended makes way for a new shell.
pub struct OpenTerminal(pub OpenParams);

impl Message for OpenTerminal {
    type Output = OpenResult;
    type Error = Refusal;
}

pub struct OpenTerminalHandler {
    terminals: Arc<Terminals>,
}

impl OpenTerminalHandler {
    pub fn new(terminals: Arc<Terminals>) -> Self {
        Self { terminals }
    }
}

impl Handler<OpenTerminal> for OpenTerminalHandler {
    async fn handle(&self, OpenTerminal(p): OpenTerminal) -> Result<OpenResult, Refusal> {
        let channel = self.terminals.channel(&p.session.workspace)?;
        if let Ok(existing) = self.terminals.find(&p.session).await {
            if existing.state().status == Status::Running {
                return Ok(OpenResult { terminal: existing.info(), opened: false });
            }
            self.terminals.replace(channel.as_ref(), &existing).await;
        }
        let place = self.terminals.executors.place(&p.session.workspace);
        let cwd = match (&p.cwd, &place.prefix) {
            (Some(cwd), _) => Some(place.path(cwd).map_err(invalid)?),
            (None, prefix) => prefix.clone(),
        };
        let term = self.terminals.spawn(&p.session, Shell { cwd, cols: p.cols, rows: p.rows, env: p.env, title: p.title }).await?;
        Ok(OpenResult { terminal: term.info(), opened: true })
    }
}
