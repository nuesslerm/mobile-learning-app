use crate::domain::types::Thread;
use std::sync::Arc;
use super::Threads;
use use_case::blocking::{Handler, Message};

/// The thread as it stands; none for an id nobody created.
pub struct ReadThread {
    pub thread: String,
}

impl Message for ReadThread {
    type Output = Option<Thread>;
    type Error = String;
}

pub struct ReadThreadHandler {
    threads: Arc<Threads>,
}

impl ReadThreadHandler {
    pub fn new(threads: Arc<Threads>) -> Self {
        Self { threads }
    }
}

impl Handler<ReadThread> for ReadThreadHandler {
    fn handle(&mut self, ReadThread { thread }: ReadThread) -> Result<Option<Thread>, String> {
        self.threads.with_thread(&thread, |t| t.cloned())
    }
}
