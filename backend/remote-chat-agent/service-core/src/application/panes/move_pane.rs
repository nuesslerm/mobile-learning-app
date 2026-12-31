use agent_api_service::panes::PaneState;
use crate::application::ports::panes::PaneRecord;
use std::convert::Infallible;
use super::Board;
use use_case::blocking::{Handler, Message};

/// Moves the pane of a thread to the state its turn is in; nothing changes when it is there already.
pub struct MovePane {
    pub thread: String,
    pub state: PaneState,
}

impl Message for MovePane {
    type Output = ();
    type Error = Infallible;
}

pub struct MovePaneHandler<'a> {
    board: &'a Board,
}

impl<'a> MovePaneHandler<'a> {
    pub fn new(board: &'a Board) -> Self {
        Self { board }
    }
}

impl Handler<MovePane> for MovePaneHandler<'_> {
    fn handle(&mut self, MovePane { thread, state }: MovePane) -> Result<(), Infallible> {
        let now = self.board.clock.now_ms();
        let mut records = self.board.records();
        match records.iter_mut().find(|r| r.thread == thread) {
            Some(record) if record.state == state => return Ok(()),
            Some(record) => {
                record.state = state;
                record.state_started_at_ms = now;
            }
            None => records.push(PaneRecord { thread, state, state_started_at_ms: now, read_at_ms: None, cleared_at_ms: None }),
        }
        self.board.save(&records);
        Ok(())
    }
}
