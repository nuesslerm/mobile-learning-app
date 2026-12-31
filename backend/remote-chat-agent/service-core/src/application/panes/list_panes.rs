use agent_api_agent::{Status, ThreadView};
use agent_api_service::panes::{pane_key, PaneState, PaneView};
use crate::application::ports::panes::PaneRecord;
use super::{Board, Failure};
use use_case::blocking::{Handler, Message};

/// Every pane of the service (of one workspace when asked), newest change first; a thread the engine no longer has is not a pane.
pub struct ListPanes {
    pub workspace: Option<String>,
}

impl Message for ListPanes {
    type Output = Vec<PaneView>;
    type Error = Failure;
}

pub struct ListPanesHandler<'a> {
    board: &'a Board,
}

impl<'a> ListPanesHandler<'a> {
    pub fn new(board: &'a Board) -> Self {
        Self { board }
    }
}

impl Handler<ListPanes> for ListPanesHandler<'_> {
    fn handle(&mut self, ListPanes { workspace }: ListPanes) -> Result<Vec<PaneView>, Failure> {
        let threads = self.board.engine.list()?;
        let records = self.board.records().clone();
        let mut panes: Vec<PaneView> = threads.iter().filter(|t| workspace.is_none() || t.workspace == workspace).map(|t| view(t, records.iter().find(|r| r.thread == t.id))).collect();
        panes.sort_by(|a, b| b.sort_at_ms.cmp(&a.sort_at_ms).then_with(|| a.pane.cmp(&b.pane)));
        Ok(panes)
    }
}

fn view(thread: &ThreadView, record: Option<&PaneRecord>) -> PaneView {
    let state = record.map_or(if thread.status == Status::Running { PaneState::Working } else { PaneState::Idle }, |r| r.state);
    let started = record.map_or(0, |r| r.state_started_at_ms);
    let finished_news = matches!(state, PaneState::Done | PaneState::Failed);
    PaneView {
        pane: pane_key(&thread.id),
        thread: thread.id.clone(),
        title: thread.title.clone(),
        workspace: thread.workspace.clone(),
        state,
        listed: record.is_none_or(|r| r.cleared_at_ms.is_none_or(|cleared| r.state_started_at_ms > cleared)),
        unread: finished_news && record.is_some_and(|r| r.read_at_ms.is_none_or(|read| read < r.state_started_at_ms)),
        clearable: state.finished(),
        sort_at_ms: started,
        state_started_at_ms: started,
    }
}
