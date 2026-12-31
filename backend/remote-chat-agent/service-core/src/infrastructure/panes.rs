//! The `service.panes` group (`agent-api-service`): the agents of the service as a person's list shows them (`application::panes`), listed, marked,
//! and moved by the events the thread engine records.
use crate::application::panes::list_panes::{ListPanes, ListPanesHandler};
use crate::application::panes::mark_panes::{MarkPanes, MarkPanesHandler};
use crate::application::panes::move_pane::{MovePane, MovePaneHandler};
use crate::application::panes::{Board, Failure};
use crate::application::ports::panes::PaneStore;
use crate::application::ports::ActivityClock;
use agent_api_agent::{FinishReason, ThreadEvent};
use agent_api_proto::{GroupName, Response};
use agent_api_service::panes::{self as api, ListParams, ListResult, Mark, MarkParams, MarkResult, PaneState, PaneView};
use async_trait::async_trait;
use rca_agent_core::{Call, Group, Served};
use rca_group_agent::ThreadEngine;
use std::sync::Arc;
use use_case::blocking::UseCase;

const SERVED: [Served; 2] = [Served::service(api::LIST, &[]), Served::service(api::MARK, &[])];

pub struct Panes {
    board: Board,
}

/// What an event of a thread's turn says the pane is doing; none for an event that says nothing about it.
fn state_after(event: &ThreadEvent) -> Option<PaneState> {
    match event {
        ThreadEvent::TurnStarted {} => Some(PaneState::Working),
        ThreadEvent::ApprovalRequested { .. } => Some(PaneState::Blocked),
        ThreadEvent::InputRequested { .. } => Some(PaneState::Waiting),
        ThreadEvent::TurnFinished { reason: FinishReason::Completed, .. } => Some(PaneState::Done),
        ThreadEvent::TurnFinished { reason: FinishReason::Failed, .. } => Some(PaneState::Failed),
        ThreadEvent::TurnFinished { reason: FinishReason::Interrupted, .. } => Some(PaneState::Interrupted),
        _ => None,
    }
}

impl Panes {
    /// The records come from `store`; one that cannot be read starts the service with none (and is logged), never refuses to start it.
    pub fn new(clock: Arc<dyn ActivityClock>, store: Arc<dyn PaneStore>, engine: Arc<dyn ThreadEngine>) -> Arc<Panes> {
        Arc::new(Panes { board: Board::new(clock, store, engine) })
    }

    /// Moves the pane of `thread` to the state the event says, if it says one that is not the pane's already.
    pub fn hear(&self, thread: &str, event: &ThreadEvent) {
        let Some(state) = state_after(event) else { return };
        let Ok(()) = UseCase::bind(MovePaneHandler::new(&self.board)).run(MovePane { thread: thread.into(), state });
    }

    fn list(&self, workspace: Option<String>) -> Result<Vec<PaneView>, Failure> {
        UseCase::bind(ListPanesHandler::new(&self.board)).run(ListPanes { workspace })
    }

    fn mark(&self, panes: Vec<String>, mark: Mark) -> Result<usize, Failure> {
        UseCase::bind(MarkPanesHandler::new(&self.board)).run(MarkPanes { panes, mark })
    }
}

pub struct PanesGroup {
    panes: Arc<Panes>,
}

impl PanesGroup {
    pub fn new(panes: Arc<Panes>) -> PanesGroup {
        PanesGroup { panes }
    }
}

#[async_trait]
impl Group for PanesGroup {
    fn name(&self) -> GroupName {
        api::GROUP
    }

    fn methods(&self) -> &[Served] {
        &SERVED
    }

    async fn handle(&self, call: Call<'_>) -> Response {
        let Call { id, method, params, .. } = call;
        let answered = match method {
            api::LIST => match ListParams::parse(params) {
                Ok(p) => self.panes.list(p.workspace).map(|panes| serde_json::to_value(ListResult { panes }).unwrap_or_default()),
                Err(e) => return e.response(id),
            },
            api::MARK => match MarkParams::parse(params) {
                Ok(p) => self.panes.mark(p.panes, p.mark).map(|marked| serde_json::to_value(MarkResult { marked }).unwrap_or_default()),
                Err(e) => return e.response(id),
            },
            other => unreachable!("the panes group does not serve {}", other.name()),
        };
        match answered {
            Ok(result) => Response::result(id, result),
            Err(failure) => Response::error(id, &failure.code, failure.message),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::ports::panes::PaneRecord;
    use agent_api_service::panes::PaneView;
    use rca_group_agent::testing::MemoryThreads;
    use rca_group_agent::NewThread;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::Mutex;

    struct Tick(AtomicU64);

    impl ActivityClock for Tick {
        fn now_ms(&self) -> u64 {
            self.0.fetch_add(10, Ordering::SeqCst)
        }
    }

    #[derive(Default)]
    struct Kept(Mutex<Vec<PaneRecord>>, AtomicU64);

    impl PaneStore for Kept {
        fn load(&self) -> Result<Vec<PaneRecord>, String> {
            Ok(self.0.lock().unwrap().clone())
        }

        fn save(&self, all: &[PaneRecord]) -> Result<(), String> {
            self.1.fetch_add(1, Ordering::SeqCst);
            *self.0.lock().unwrap() = all.to_vec();
            Ok(())
        }
    }

    fn rig() -> (Arc<MemoryThreads>, Arc<Kept>, Arc<Panes>) {
        let engine = Arc::new(MemoryThreads::default());
        for (id, workspace) in [("a", "w1"), ("b", "w2")] {
            engine.create(NewThread { id: id.into(), title: format!("thread {id}"), workspace: Some(workspace.into()), driver: None, model: None }).unwrap();
        }
        let store = Arc::new(Kept::default());
        let panes = Panes::new(Arc::new(Tick(AtomicU64::new(1000))), store.clone(), engine.clone());
        (engine, store, panes)
    }

    fn finish(reason: FinishReason) -> ThreadEvent {
        ThreadEvent::TurnFinished { reason, cause: None, provider_completion: None }
    }

    fn only(panes: &Panes, workspace: &str) -> PaneView {
        let mut list = panes.list(Some(workspace.into())).unwrap();
        assert_eq!(list.len(), 1);
        list.remove(0)
    }

    #[test]
    fn given_a_turn_that_finished_when_the_pane_is_read_then_cleared_then_changed_again_then_it_is_unread_then_read_then_unlisted_then_listed_again() {
        // Given a thread that never ran, and one whose turn started and completed
        let (_engine, _store, panes) = rig();
        let idle = only(&panes, "w2");
        assert_eq!((idle.state, idle.listed, idle.unread, idle.clearable, idle.pane.as_str()), (PaneState::Idle, true, false, true, "thread:b"));
        panes.hear("a", &ThreadEvent::TurnStarted {});
        let working = only(&panes, "w1");
        assert_eq!((working.state, working.clearable, working.unread), (PaneState::Working, false, false));
        panes.hear("a", &finish(FinishReason::Completed));
        // Then the pane is done, unread and clearable, and it sorts before the one that never ran
        let done = only(&panes, "w1");
        assert_eq!((done.state, done.unread, done.clearable, done.listed, done.workspace.as_deref(), done.title.as_str()), (PaneState::Done, true, true, true, Some("w1"), "thread a"));
        assert_eq!(panes.list(None).unwrap().iter().map(|p| p.thread.as_str()).collect::<Vec<_>>(), ["a", "b"]);
        // And marking it read clears the unread, unread brings it back, clear unlists it, and a new turn lists it again
        assert_eq!(panes.mark(vec!["thread:a".into()], Mark::Read).unwrap(), 1);
        assert!(!only(&panes, "w1").unread);
        assert_eq!(panes.mark(vec!["thread:a".into()], Mark::Unread).unwrap(), 1);
        assert!(only(&panes, "w1").unread);
        assert_eq!(panes.mark(vec!["thread:a".into()], Mark::Clear).unwrap(), 1);
        assert!(!only(&panes, "w1").listed);
        panes.hear("a", &ThreadEvent::TurnStarted {});
        let again = only(&panes, "w1");
        assert_eq!((again.listed, again.state), (true, PaneState::Working));
    }

    #[test]
    fn given_panes_the_service_does_not_have_or_that_are_not_over_when_marked_then_only_the_clearable_known_ones_count_and_an_interrupt_is_not_news() {
        let (_engine, _store, panes) = rig();
        panes.hear("a", &ThreadEvent::TurnStarted {});
        // Then a running pane is not cleared, an unknown pane and a key that names no thread are ignored, and a read of a known one counts
        assert_eq!(panes.mark(vec!["thread:a".into(), "thread:ghost".into(), "tab:1:x".into()], Mark::Clear).unwrap(), 0);
        assert_eq!(panes.mark(vec!["thread:a".into(), "thread:ghost".into()], Mark::Read).unwrap(), 1);
        // And an interrupted turn leaves the pane over but not unread
        panes.hear("a", &finish(FinishReason::Interrupted));
        let stopped = only(&panes, "w1");
        assert_eq!((stopped.state, stopped.unread, stopped.clearable), (PaneState::Interrupted, false, true));
        // And a question and a permission request put the pane in the state that waits
        panes.hear("a", &ThreadEvent::InputRequested { request: "r".into(), prompt: "which?".into(), options: vec![], questions: vec![] });
        assert_eq!(only(&panes, "w1").state, PaneState::Waiting);
        panes.hear("a", &ThreadEvent::ApprovalRequested { approval: "p".into(), tool: "bash".into(), args: serde_json::json!({}) });
        assert_eq!(only(&panes, "w1").state, PaneState::Blocked);
    }

    #[test]
    fn given_records_kept_in_a_store_when_the_service_restarts_then_the_new_panes_have_the_states_reads_and_clears() {
        // Given a pane that finished, was read and then cleared, in a store
        let (engine, store, panes) = rig();
        panes.hear("a", &finish(FinishReason::Failed));
        panes.mark(vec!["thread:a".into()], Mark::Read).unwrap();
        panes.mark(vec!["thread:a".into()], Mark::Clear).unwrap();
        // When a new Panes starts over the same store and engine
        let restarted = Panes::new(Arc::new(Tick(AtomicU64::new(9000))), store, engine);
        // Then it lists the pane as failed, read and unlisted
        let pane = only(&restarted, "w1");
        assert_eq!((pane.state, pane.unread, pane.listed), (PaneState::Failed, false, false));
    }

    #[test]
    fn given_marks_that_do_not_apply_when_marked_then_no_record_is_made_and_nothing_is_saved() {
        // Given panes that never ran and a store that has not been written
        let (_engine, store, panes) = rig();
        // When a running-or-idle pane is cleared, an unknown one is read and a pane with no record is marked unread
        assert_eq!(panes.mark(vec!["thread:a".into()], Mark::Clear).unwrap(), 0);
        assert_eq!(panes.mark(vec!["thread:ghost".into()], Mark::Read).unwrap(), 0);
        assert_eq!(panes.mark(vec!["thread:a".into()], Mark::Unread).unwrap(), 1);
        // Then the store holds no record and was never saved
        assert_eq!((store.0.lock().unwrap().len(), store.1.load(Ordering::SeqCst)), (0, 0));
        // And a read that applies makes the one record and saves once
        assert_eq!(panes.mark(vec!["thread:a".into()], Mark::Read).unwrap(), 1);
        assert_eq!((store.0.lock().unwrap().iter().map(|r| r.thread.clone()).collect::<Vec<_>>(), store.1.load(Ordering::SeqCst)), (vec!["a".to_string()], 1));
    }

    #[test]
    fn given_a_record_of_a_thread_the_engine_no_longer_lists_when_a_mark_is_made_then_that_record_is_dropped() {
        // Given a store holding a record for a thread the engine does not have and one for a thread it does
        let engine = Arc::new(MemoryThreads::default());
        engine.create(NewThread { id: "a".into(), title: "thread a".into(), workspace: None, driver: None, model: None }).unwrap();
        let store = Arc::new(Kept::default());
        let old = |thread: &str| PaneRecord { thread: thread.into(), state: PaneState::Done, state_started_at_ms: 5, read_at_ms: None, cleared_at_ms: None };
        store.save(&[old("gone"), old("a")]).unwrap();
        let panes = Panes::new(Arc::new(Tick(AtomicU64::new(1000))), store.clone(), engine);
        // When a mark that marks nothing is made
        assert_eq!(panes.mark(vec!["thread:ghost".into()], Mark::Read).unwrap(), 0);
        // Then the record of the missing thread is gone from the store and the other stays
        assert_eq!(store.0.lock().unwrap().iter().map(|r| r.thread.clone()).collect::<Vec<_>>(), ["a"]);
    }
}
