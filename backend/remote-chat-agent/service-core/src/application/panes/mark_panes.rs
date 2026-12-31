use agent_api_service::panes::{thread_of, Mark, PaneState};
use crate::application::ports::panes::PaneRecord;
use super::{Board, Failure};
use use_case::blocking::{Handler, Message};

/// Marks the panes named that are panes of the service (and, for a clear, are over), and says how many were marked. A record is made only for a
/// mark that applies, and the records of threads the engine no longer lists are dropped.
pub struct MarkPanes {
    pub panes: Vec<String>,
    pub mark: Mark,
}

impl Message for MarkPanes {
    type Output = usize;
    type Error = Failure;
}

pub struct MarkPanesHandler<'a> {
    board: &'a Board,
}

impl<'a> MarkPanesHandler<'a> {
    pub fn new(board: &'a Board) -> Self {
        Self { board }
    }
}

impl Handler<MarkPanes> for MarkPanesHandler<'_> {
    fn handle(&mut self, MarkPanes { panes, mark }: MarkPanes) -> Result<usize, Failure> {
        let known: Vec<String> = self.board.engine.list()?.into_iter().map(|t| t.id).collect();
        let now = self.board.clock.now_ms();
        let mut records = self.board.records();
        let kept = records.len();
        records.retain(|r| known.contains(&r.thread));
        let pruned = records.len() != kept;
        let (mut marked, mut changed) = (0, pruned);
        for thread in panes.iter().filter_map(|p| thread_of(p)).filter(|t| known.iter().any(|k| k == t)) {
            let at = records.iter().position(|r| r.thread == thread);
            match (mark, at) {
                (Mark::Read, Some(at)) => records[at].read_at_ms = Some(now),
                (Mark::Read, None) => records.push(PaneRecord { thread: thread.into(), state: PaneState::Idle, state_started_at_ms: 0, read_at_ms: Some(now), cleared_at_ms: None }),
                (Mark::Unread, Some(at)) => records[at].read_at_ms = None,
                (Mark::Unread, None) => {
                    marked += 1;
                    continue;
                }
                (Mark::Clear, Some(at)) if records[at].state.finished() => records[at].cleared_at_ms = Some(now.max(records[at].state_started_at_ms)),
                (Mark::Clear, _) => continue,
            }
            marked += 1;
            changed = true;
        }
        if changed {
            self.board.save(&records);
        }
        Ok(marked)
    }
}
