use super::refusal::Refusal;
use super::terminal::Terminal;
use super::terminals::Terminals;
use agent_api_terminal::{snapshot_event, AttachParams, AttachResult};
use rca_agent_core::{EventSink, Following};
use std::sync::Arc;
use use_case::{Handler, Message};

/// Follows the output of a terminal from an offset: a snapshot first when the reader has none or is older than the tail, then each piece as the
/// shell writes it, until the terminal is closed or the peer is gone.
pub struct AttachTerminal {
    pub params: AttachParams,
    pub sink: Arc<dyn EventSink>,
}

impl Message for AttachTerminal {
    /// Where the output stands, and the stream to run once that is answered.
    type Output = (AttachResult, Following);
    type Error = Refusal;
}

pub struct AttachTerminalHandler {
    terminals: Arc<Terminals>,
}

impl AttachTerminalHandler {
    pub fn new(terminals: Arc<Terminals>) -> Self {
        Self { terminals }
    }
}

impl Handler<AttachTerminal> for AttachTerminalHandler {
    async fn handle(&self, AttachTerminal { params: p, sink }: AttachTerminal) -> Result<(AttachResult, Following), Refusal> {
        let term = self.terminals.find(&p.session).await?;
        let info = term.info();
        let reset = Terminal::must_reset(&info, p.after_offset)?;
        let snapshot = p.after_offset.is_none() || reset;
        let start = if snapshot { info.base_offset } else { p.after_offset.unwrap_or_default() };
        let answer = AttachResult { workspace: info.workspace.clone(), terminal: info.terminal.clone(), after_offset: p.after_offset, start_offset: start, offset: info.offset, reset, cols: info.cols, rows: info.rows, status: info.status, exit_code: info.exit_code };
        let mut changes = term.watch();
        let (first, mut cursor) = if snapshot {
            let s = term.state();
            let (at, bytes) = s.tail_from(0, usize::MAX);
            (Some(snapshot_event(&info, at, bytes, reset)), at + bytes.len() as u64)
        } else {
            (None, start)
        };
        let mut seen_cleared = term.state().cleared;
        let topic = format!("terminal/{}/{}", info.workspace, info.terminal);
        let job = Box::pin(async move {
            if let Some(first) = first {
                if !sink.send_replay(&first).await {
                    return;
                }
            }
            let mut announced = false;
            loop {
                match term.next_for(cursor, &mut seen_cleared, &mut announced) {
                    Some((event, after, done)) => {
                        cursor = after;
                        if !sink.send_replay(&event).await || done {
                            return;
                        }
                    }
                    None => {
                        if changes.changed().await.is_err() {
                            return;
                        }
                    }
                }
            }
        });
        Ok((answer, Following { topic, job }))
    }
}
