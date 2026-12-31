use super::refusal::Refusal;
use super::terminal::Terminal;
use super::terminals::Terminals;
use agent_api_terminal::{b64, AttachParams, ReadResult};
use std::sync::Arc;
use use_case::{Handler, Message};

/// The tail the service keeps from an offset, as one answer: what an attach replays, without the stream that follows it.
pub struct ReadTerminal(pub AttachParams);

impl Message for ReadTerminal {
    type Output = ReadResult;
    type Error = Refusal;
}

pub struct ReadTerminalHandler {
    terminals: Arc<Terminals>,
}

impl ReadTerminalHandler {
    pub fn new(terminals: Arc<Terminals>) -> Self {
        Self { terminals }
    }
}

impl Handler<ReadTerminal> for ReadTerminalHandler {
    async fn handle(&self, ReadTerminal(p): ReadTerminal) -> Result<ReadResult, Refusal> {
        let term = self.terminals.find(&p.session).await?;
        let info = term.info();
        let reset = Terminal::must_reset(&info, p.after_offset)?;
        let (start, bytes) = {
            let s = term.state();
            let (at, bytes) = s.tail_from(p.after_offset.unwrap_or(0), usize::MAX);
            (at, bytes.to_vec())
        };
        Ok(ReadResult { workspace: info.workspace, terminal: info.terminal, after_offset: p.after_offset, start_offset: start, offset: start + bytes.len() as u64, reset, data: b64::encode(&bytes), cols: info.cols, rows: info.rows, status: info.status, exit_code: info.exit_code })
    }
}
