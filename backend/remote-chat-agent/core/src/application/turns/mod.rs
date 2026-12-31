//! What the engine asks of the agents: a turn is started, stopped and answered at the backend of the thread's CLI, and what the agent then
//! reports is read into the engine's log. A turn that cannot be started ends in an error session, so whoever waits on it hears of it.

pub mod abort_stale_turn;
pub mod answer_approval;
pub mod answer_question;
pub mod interrupt_turn;
pub mod start_turn;
pub mod stop_session;

pub(crate) mod ingestion;
mod translate;

use crate::domain::types::{Activity, Body, Command, Event, Session, Thread};
use ingestion::Ingestions;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use super::ports::Backend;
use super::threads::Threads;

/// What differs between the engine behind the chat stream and the one behind the thread view.
#[derive(Clone, Copy)]
pub struct Options {
    /// Tool activities carry their input and output.
    pub tool_data: bool,
    /// A loop that has not ended after this long is cut: the session ends in error and the agent is told to abort.
    pub turn_deadline: Option<Duration>,
}

/// The agents turns run at, and what this process remembers of the turns it gave them.
pub struct Turns {
    pub(super) threads: Arc<Threads>,
    pub(crate) backends: HashMap<String, Arc<dyn Backend>>,
    pub(super) ingestions: Arc<Ingestions>,
    pub(super) options: Options,
    /// Threads whose recorded session was already offered to the backend: a session stopped in this process is not taken back.
    adopted: Mutex<HashSet<String>>,
    /// File parts waiting to go out with the turn whose message id they were filed under.
    files: Mutex<HashMap<String, Vec<Value>>>,
}

impl Turns {
    pub fn new(threads: Arc<Threads>, backends: Vec<Arc<dyn Backend>>, options: Options) -> Self {
        Self {
            threads,
            backends: backends.into_iter().map(|b| (b.provider().to_string(), b)).collect(),
            ingestions: Arc::new(Ingestions::default()),
            options,
            adopted: Mutex::new(HashSet::new()),
            files: Mutex::new(HashMap::new()),
        }
    }

    /// Files a picture to be sent with the turn that starts with this message; it must be filed before the turn is dispatched.
    pub(crate) fn attach_files(&self, message_id: &str, files: Vec<Value>) {
        self.files.lock().unwrap_or_else(|e| e.into_inner()).insert(message_id.to_string(), files);
    }

    /// Takes the files filed for a turn, whether it starts or was never dispatched.
    pub(crate) fn take_files(&self, message_id: &str) -> Vec<Value> {
        self.files.lock().unwrap_or_else(|e| e.into_inner()).remove(message_id).unwrap_or_default()
    }

    /// The first time a thread is looked at in this process: its recorded session becomes the backend's, when the backend lost it.
    pub(super) fn adopt(&self, thread: &Thread, backend: &Arc<dyn Backend>) {
        if !self.adopted.lock().unwrap_or_else(|e| e.into_inner()).insert(thread.id.clone()) || backend.session_for(&thread.id).is_some() {
            return;
        }
        if let Some(session) = thread.session.as_ref().and_then(|s| s.provider_session_id.as_deref()) {
            backend.adopt_session(&thread.id, session);
        }
    }

    /// A command the engine accepted whose backend call failed: an error activity on the thread, so whoever watches it hears.
    pub(crate) fn record_failure(&self, event: &Event, message: &str) {
        let activity = Activity {
            id: self.threads.ids.uuid(),
            tone: "error".into(),
            kind: "command-failed".into(),
            summary: format!("{} failed", event.kind.trim_start_matches("thread.").trim_end_matches("-requested")),
            payload: serde_json::json!({ "commandId": event.command_id, "message": message }),
            turn_id: None,
            sequence: None,
            created_at: self.threads.clock.now_iso(),
        };
        let command = Command { command_id: format!("provider:command-failed:{}", self.threads.ids.uuid()), thread_id: event.thread_id.clone(), body: Body::ActivityAppend { activity } };
        if let Err(e) = self.threads.dispatch(command, "provider") {
            tracing::warn!(thread_id = %event.thread_id, error = %e, "reactor.record_failure.dispatch_failed");
        }
    }

    /// The backend of the thread's chosen CLI; None when the engine has never seen the thread or has no such backend.
    pub(super) fn backend_of(&self, thread_id: &str) -> Result<Option<Arc<dyn Backend>>, String> {
        let Some(thread) = self.threads.with_thread(thread_id, |t| t.cloned())? else { return Ok(None) };
        let backend = self.backends.get(&thread.model_selection.cli).cloned();
        if let Some(backend) = &backend {
            self.adopt(&thread, backend);
        }
        Ok(backend)
    }

    /// An error session: what a turn that cannot run leaves behind, so the stream waiting on it ends.
    pub(super) fn fail_turn(&self, thread: &Thread, backend: &Arc<dyn Backend>, message: String) {
        let session = Session {
            cli: thread.model_selection.cli.clone(),
            provider_session_id: backend.session_for(&thread.id),
            status: "error".into(),
            active_turn_id: None,
            last_error: Some(message),
        };
        let command = Command { command_id: format!("provider:turn-failed:{}", self.threads.ids.uuid()), thread_id: thread.id.clone(), body: Body::SessionSet { session } };
        if let Err(e) = self.threads.dispatch(command, "provider") {
            tracing::warn!(thread_id = %thread.id, error = %e, "reactor.fail_turn.dispatch_failed");
        }
    }
}
