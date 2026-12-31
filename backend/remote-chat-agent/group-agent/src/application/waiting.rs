//! The requests of running turns that wait for a person.
use agent_api_agent::requests::Decision;
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use tokio::sync::oneshot;

/// What a person's answer was, as the waiting tool call learns it.
#[derive(Debug, Clone, PartialEq)]
pub enum Reply {
    Approval(Decision),
    Input(String),
    Dismissed,
}

struct Waiter {
    thread: String,
    reply: oneshot::Sender<Reply>,
}

/// The requests that wait for a person, by id, and the tools the person allowed for the rest of a thread's session.
#[derive(Default)]
pub struct Waiting {
    open: Mutex<HashMap<String, Waiter>>,
    granted: Mutex<HashSet<(String, String)>>,
}

impl Waiting {
    fn open(&self) -> std::sync::MutexGuard<'_, HashMap<String, Waiter>> {
        self.open.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn granted(&self) -> std::sync::MutexGuard<'_, HashSet<(String, String)>> {
        self.granted.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Starts waiting for the answer to `request` of `thread`.
    pub(crate) fn wait(&self, thread: &str, request: &str) -> oneshot::Receiver<Reply> {
        let (reply, answer) = oneshot::channel();
        self.open().insert(request.to_string(), Waiter { thread: thread.to_string(), reply });
        answer
    }

    /// Gives the call waiting on `request` of `thread` its answer; whether one was waiting.
    pub(crate) fn resolve(&self, thread: &str, request: &str, reply: Reply) -> bool {
        let mut open = self.open();
        match open.get(request) {
            Some(waiter) if waiter.thread == thread => open.remove(request).is_some_and(|w| w.reply.send(reply).is_ok()),
            _ => false,
        }
    }

    pub(crate) fn forget(&self, request: &str) {
        self.open().remove(request);
    }

    /// Lets go of every request of `thread` that waits: the turn that asked is over, so nobody can answer it.
    pub(crate) fn release(&self, thread: &str) {
        self.open().retain(|_, waiter| waiter.thread != thread);
    }

    pub(crate) fn grant(&self, thread: &str, tool: &str) {
        self.granted().insert((thread.to_string(), tool.to_string()));
    }

    pub(crate) fn is_granted(&self, thread: &str, tool: &str) -> bool {
        self.granted().contains(&(thread.to_string(), tool.to_string()))
    }

    pub(crate) fn forget_grants(&self, thread: &str) {
        self.granted().retain(|(granted, _)| granted != thread);
    }
}
