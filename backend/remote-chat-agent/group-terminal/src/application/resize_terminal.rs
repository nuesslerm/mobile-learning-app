use super::refusal::Refusal;
use super::terminals::Terminals;
use agent_api_terminal::{ResizeParams, Resized};
use exec_pty::PTY_RESIZE;
use serde_json::json;
use std::sync::Arc;
use use_case::{Handler, Message};

/// Gives the shell another size.
pub struct ResizeTerminal(pub ResizeParams);

impl Message for ResizeTerminal {
    type Output = Resized;
    type Error = Refusal;
}

pub struct ResizeTerminalHandler {
    terminals: Arc<Terminals>,
}

impl ResizeTerminalHandler {
    pub fn new(terminals: Arc<Terminals>) -> Self {
        Self { terminals }
    }
}

impl Handler<ResizeTerminal> for ResizeTerminalHandler {
    async fn handle(&self, ResizeTerminal(p): ResizeTerminal) -> Result<Resized, Refusal> {
        let term = self.terminals.find(&p.session).await?;
        self.terminals.channel(&term.workspace)?.call(PTY_RESIZE, json!({"pty": term.pty, "cols": p.cols, "rows": p.rows})).await?;
        term.changed(|s| {
            s.cols = p.cols;
            s.rows = p.rows;
        });
        Ok(Resized { cols: p.cols, rows: p.rows })
    }
}
