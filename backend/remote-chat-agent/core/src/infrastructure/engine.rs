//! The command engine: each action on its threads is a use case; what is read back in a loop, or for every event of a turn, is asked of the
//! threads it holds.

use crate::application::ports::store::Store;
use crate::application::ports::{Clock, IdSource};
use crate::application::threads::dispatch_command::{DispatchCommand, DispatchCommandHandler};
use crate::application::threads::follow_thread::{FollowThread, FollowThreadHandler};
use crate::application::threads::list_threads::{ListThreads, ListThreadsHandler};
use crate::application::threads::read_events::{ReadEvents, ReadEventsHandler};
use crate::application::threads::read_family::{ReadFamily, ReadFamilyHandler};
use crate::application::threads::read_shelf::{ReadShelf, ReadShelfHandler};
use crate::application::threads::read_thread::{ReadThread, ReadThreadHandler};
use crate::application::threads::read_turn_diff::{ReadTurnDiff, ReadTurnDiffHandler};
use crate::application::threads::recover_threads::{RecoverThreads, RecoverThreadsHandler, StaleTurn};
use crate::application::threads::search_threads::{SearchThreads, SearchThreadsHandler};
use crate::application::threads::{NeutralView, Threads};
use crate::domain::queries::{Cursor, SearchHit, Shelf, ShelfPage};
use crate::domain::types::{Command, Event, Receipt, ShellItem, Summary, Thread, ThreadItem};
use std::sync::Arc;
use tokio::sync::mpsc::UnboundedSender as Sender;
use use_case::blocking::UseCase;

pub struct Engine {
    threads: Arc<Threads>,
}

impl Engine {
    pub fn new(store: Box<dyn Store>, default_cwd: String, clock: Arc<dyn Clock>, ids: Arc<dyn IdSource>) -> Self {
        Self { threads: Arc::new(Threads::new(store, default_cwd, clock, ids)) }
    }

    pub(super) fn threads(&self) -> Arc<Threads> {
        Arc::clone(&self.threads)
    }

    pub fn ids(&self) -> Arc<dyn IdSource> {
        Arc::clone(&self.threads.ids)
    }

    /// A fresh UUID from the engine's id source.
    pub fn new_id(&self) -> String {
        self.threads.ids.uuid()
    }

    pub fn start(&self) -> Result<Vec<StaleTurn>, String> {
        UseCase::bind(RecoverThreadsHandler::new(self.threads())).run(RecoverThreads)
    }

    pub fn dispatch(&self, command: Command, actor: &str) -> Result<Receipt, String> {
        UseCase::bind(DispatchCommandHandler::new(self.threads())).run(DispatchCommand { command, actor: actor.to_string() })
    }

    /// Commits what a running turn reports, one event of its stream: `dispatch` without a span, as a turn reports thousands.
    pub fn record(&self, command: Command, actor: &str) -> Result<Receipt, String> {
        self.threads.dispatch(command, actor)
    }

    pub fn with_thread<R>(&self, thread: &str, f: impl FnOnce(Option<&Thread>) -> R) -> Result<R, String> {
        self.threads.with_thread(thread, f)
    }

    pub fn get_thread(&self, thread: &str) -> Result<Option<Thread>, String> {
        UseCase::bind(ReadThreadHandler::new(self.threads())).run(ReadThread { thread: thread.to_string() })
    }

    pub fn list_threads(&self) -> Vec<Summary> {
        self.threads.summaries()
    }

    pub fn neutral_thread(&self, thread: &str) -> Result<Option<NeutralView>, String> {
        self.threads.neutral_thread(thread)
    }

    pub fn neutral_threads(&self) -> Result<Vec<NeutralView>, String> {
        UseCase::bind(ListThreadsHandler::new(self.threads())).run(ListThreads)
    }

    pub fn search_threads(&self, query: &str, limit: usize) -> Result<Vec<SearchHit>, String> {
        UseCase::bind(SearchThreadsHandler::new(self.threads())).run(SearchThreads { query: query.to_string(), limit })
    }

    pub fn thread_family(&self, thread: &str) -> Result<(Option<String>, Vec<NeutralView>), String> {
        UseCase::bind(ReadFamilyHandler::new(self.threads())).run(ReadFamily { thread: thread.to_string() })
    }

    pub fn thread_shelf(&self, which: Shelf, before: Option<Cursor>, limit: usize) -> Result<(ShelfPage, Vec<NeutralView>), String> {
        UseCase::bind(ReadShelfHandler::new(self.threads())).run(ReadShelf { which, before, limit })
    }

    pub fn neutral_events(&self, thread: &str, after: i64) -> Result<Option<(Vec<Event>, i64)>, String> {
        UseCase::bind(ReadEventsHandler::new(self.threads())).run(ReadEvents { thread: thread.to_string(), after })
    }

    pub fn get_turn_diff(&self, thread: &str, turn: &str) -> Result<Option<String>, String> {
        UseCase::bind(ReadTurnDiffHandler::new(self.threads())).run(ReadTurnDiff { thread: thread.to_string(), turn: turn.to_string() })
    }

    pub fn cwd_of(&self, thread: &str) -> Option<String> {
        self.threads.cwd_of(thread)
    }

    pub fn subscribe_thread_with(&self, thread: &str, after: Option<i64>, items: Sender<ThreadItem>) -> Result<(), String> {
        UseCase::bind(FollowThreadHandler::new(self.threads())).run(FollowThread { thread: thread.to_string(), after, items })
    }

    pub fn subscribe_shell_with(&self, items: Sender<ShellItem>) {
        self.threads.follow_all(items);
    }
}
