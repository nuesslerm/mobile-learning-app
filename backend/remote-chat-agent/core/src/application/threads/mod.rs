//! The threads the engine holds and the log behind them: one lock around decide, append, project and notify so concurrent commands never
//! mint the same sequence number, and lazy hydration of a thread from its log.

pub mod dispatch_command;
pub mod follow_thread;
pub mod list_threads;
pub mod read_events;
pub mod read_family;
pub mod read_shelf;
pub mod read_thread;
pub mod read_turn_diff;
pub mod recover_threads;
pub mod search_threads;

use crate::domain::decider::{decide, materialize_internal, Context, Decision};
use crate::domain::lifecycle::Lifecycle;
use crate::domain::projector::{project, NeutralThread, ReadModel};
use crate::domain::types::{Body, Command, Event, Receipt, ShellItem, Summary, Thread, ThreadItem};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};
use super::ports::store::Store;
use super::ports::{Clock, IdSource};
use tokio::sync::mpsc::UnboundedSender as Sender;

pub(crate) type Hook = Arc<dyn Fn(&[Event]) + Send + Sync>;

pub(crate) struct State {
    pub(super) model: ReadModel,
    pub(super) summaries: Vec<Summary>,
    pub(super) thread_listeners: HashMap<String, Vec<Sender<ThreadItem>>>,
    shell_listeners: Vec<Sender<ShellItem>>,
}

pub struct Threads {
    pub(crate) clock: Arc<dyn Clock>,
    pub(crate) ids: Arc<dyn IdSource>,
    pub(super) store: Box<dyn Store>,
    default_cwd: String,
    state: Mutex<State>,
    on_events: Mutex<Option<Hook>>,
}

/// The kind of the event that holds one neutral event of the agent API.
pub const NEUTRAL_EVENT: &str = crate::domain::decider::NEUTRAL_KIND;

/// A thread of the agent API: its summary, what it was created with and what its lifecycle keeps (settle, lineage, queue, a merge that waits).
#[derive(Debug, Clone)]
pub struct NeutralView {
    pub thread: Summary,
    pub neutral: NeutralThread,
    pub lifecycle: Lifecycle,
}

pub(super) fn neutral_view(st: &State, thread_id: &str) -> Option<NeutralView> {
    let neutral = st.model.neutral.get(thread_id)?;
    st.model.threads.get(thread_id).map(|thread| NeutralView { thread: thread.summary(), neutral: neutral.clone(), lifecycle: thread.lifecycle.clone() })
}

pub(super) fn set_summary(summaries: &mut Vec<Summary>, summary: Summary) {
    match summaries.iter_mut().find(|s| s.id == summary.id) {
        Some(existing) => *existing = summary,
        None => summaries.push(summary),
    }
}

impl Threads {
    pub fn new(store: Box<dyn Store>, default_cwd: String, clock: Arc<dyn Clock>, ids: Arc<dyn IdSource>) -> Self {
        Self {
            store,
            default_cwd,
            state: Mutex::new(State { model: ReadModel::empty(&clock.now_iso()), summaries: Vec::new(), thread_listeners: Default::default(), shell_listeners: Vec::new() }),
            on_events: Mutex::new(None),
            clock,
            ids,
        }
    }

    /// The side channel every committed batch of events goes to (the reactor); it must not block.
    pub(crate) fn set_on_events(&self, hook: Hook) {
        *self.on_events.lock().unwrap_or_else(|e| e.into_inner()) = Some(hook);
    }

    pub(super) fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Loads a thread the process has not seen yet from its snapshot and log.
    pub(super) fn hydrate(&self, st: &mut State, thread_id: &str) -> Result<(), String> {
        if st.model.threads.contains_key(thread_id) {
            return Ok(());
        }
        let snapshot = self.store.read_snapshot(thread_id)?;
        let events = self.store.read_events(thread_id, None)?;
        if let Some(thread) = snapshot {
            st.model.threads.insert(thread_id.to_string(), thread);
        }
        let base = st.model.snapshot_sequence;
        for event in &events {
            project(&mut st.model, event);
            st.model.snapshot_sequence = base.max(event.sequence);
        }
        if let Some(thread) = st.model.threads.get(thread_id) {
            let summary = thread.summary();
            set_summary(&mut st.summaries, summary);
        }
        Ok(())
    }

    pub(super) fn commit(&self, st: &mut State, command_id: &str, thread_id: &str, events: Vec<Event>) -> Result<Receipt, String> {
        if !events.is_empty() {
            self.store.append(thread_id, &events)?;
        }
        for event in &events {
            project(&mut st.model, event);
        }
        if let Some(thread) = st.model.threads.get(thread_id) {
            let summary = thread.summary();
            set_summary(&mut st.summaries, summary);
        }
        for event in &events {
            if let Some(listeners) = st.thread_listeners.get_mut(thread_id) {
                listeners.retain(|tx| tx.send(ThreadItem::Event(event.clone())).is_ok());
            }
            st.shell_listeners.retain(|tx| tx.send(ShellItem::Event(event.clone())).is_ok());
        }
        if st.thread_listeners.get(thread_id).is_some_and(Vec::is_empty) {
            st.thread_listeners.remove(thread_id);
        }
        let hook = self.on_events.lock().unwrap_or_else(|e| e.into_inner()).clone();
        if let Some(hook) = hook {
            hook(&events);
        }
        Ok(Receipt { command_id: command_id.to_string(), accepted: true, events, error: None })
    }

    pub(super) fn context<'a>(&'a self, now: &'a dyn Fn() -> String, new_id: &'a dyn Fn() -> String, actor: &'a str, source_events: &'a [Event]) -> Context<'a> {
        Context { now, new_id, default_cwd: &self.default_cwd, actor, now_ms: self.clock.now_ms(), source_events }
    }

    /// Decides the command against the thread's state and commits what it decides under the one lock, so no two commands mint the same number. A
    /// fork or a merge back also needs the thread it names: it is loaded from its log first, and a fork is given that log to copy.
    pub(crate) fn dispatch(&self, command: Command, actor: &str) -> Result<Receipt, String> {
        let mut st = self.lock();
        self.hydrate(&mut st, &command.thread_id)?;
        let other = match &command.body {
            Body::Fork { source, .. } | Body::MergeBack { source, .. } => Some(source.clone()),
            _ => None,
        };
        let mut source_events = Vec::new();
        if let Some(source) = &other {
            self.hydrate(&mut st, source)?;
            if matches!(command.body, Body::Fork { .. }) {
                source_events = self.store.read_events(source, None)?;
            }
        }
        let (now, id) = (|| self.clock.now_iso(), || self.ids.uuid());
        let ctx = self.context(&now, &id, actor, &source_events);
        if command.is_internal() {
            let events = materialize_internal(&st.model, &command, &ctx);
            return self.commit(&mut st, &command.command_id, &command.thread_id, events);
        }
        match decide(&st.model, &command, &ctx) {
            Decision::Rejected { code, message } => Ok(Receipt { command_id: command.command_id, accepted: false, events: Vec::new(), error: Some((code, message)) }),
            Decision::Accepted(events) => self.commit(&mut st, &command.command_id, &command.thread_id, events),
        }
    }

    pub(crate) fn with_thread<R>(&self, thread_id: &str, f: impl FnOnce(Option<&Thread>) -> R) -> Result<R, String> {
        let mut st = self.lock();
        self.hydrate(&mut st, thread_id)?;
        Ok(f(st.model.threads.get(thread_id)))
    }

    /// Every thread the engine knows of, as its summary.
    pub(crate) fn summaries(&self) -> Vec<Summary> {
        self.lock().summaries.clone()
    }

    /// A thread of the agent API as the engine holds it: its summary and what the agent API keeps beside it. None for an id that was not created
    /// by a `NeutralCreate` (a thread of the thread view is not one).
    pub(crate) fn neutral_thread(&self, thread_id: &str) -> Result<Option<NeutralView>, String> {
        let mut st = self.lock();
        self.hydrate(&mut st, thread_id)?;
        Ok(neutral_view(&st, thread_id))
    }

    pub(super) fn hydrate_all(&self, st: &mut State) -> Result<(), String> {
        let ids: Vec<String> = st.summaries.iter().map(|s| s.id.clone()).collect();
        for id in &ids {
            self.hydrate(st, id)?;
        }
        Ok(())
    }

    /// The thread's working directory, for the adapters; None when the engine has never seen the thread.
    pub(crate) fn cwd_of(&self, thread_id: &str) -> Option<String> {
        let mut st = self.lock();
        self.hydrate(&mut st, thread_id).ok()?;
        st.model.threads.get(thread_id).map(|t| t.cwd.clone())
    }

    /// The channel gets every summary, then `Synchronized`, then every event of every thread.
    pub(crate) fn follow_all(&self, tx: Sender<ShellItem>) {
        let mut st = self.lock();
        let _ = tx.send(ShellItem::Snapshot(st.summaries.clone()));
        let _ = tx.send(ShellItem::Synchronized);
        st.shell_listeners.push(tx);
    }
}
