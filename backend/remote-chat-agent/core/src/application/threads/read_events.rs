use crate::domain::types::Event;
use std::sync::Arc;
use super::{Threads, NEUTRAL_EVENT};
use use_case::blocking::{Handler, Message};

/// The neutral events of a thread after `after`.
pub struct ReadEvents {
    pub thread: String,
    pub after: i64,
}

impl Message for ReadEvents {
    /// The events, oldest first, and the sequence of the thread's newest; none for a thread that is not the agent API's.
    type Output = Option<(Vec<Event>, i64)>;
    type Error = String;
}

pub struct ReadEventsHandler {
    threads: Arc<Threads>,
}

impl ReadEventsHandler {
    pub fn new(threads: Arc<Threads>) -> Self {
        Self { threads }
    }
}

impl Handler<ReadEvents> for ReadEventsHandler {
    fn handle(&mut self, ReadEvents { thread, after }: ReadEvents) -> Result<Option<(Vec<Event>, i64)>, String> {
        let mut st = self.threads.lock();
        self.threads.hydrate(&mut st, &thread)?;
        let Some(neutral) = st.model.neutral.get(&thread) else { return Ok(None) };
        let events = self.threads.store.read_events(&thread, Some(after))?.into_iter().filter(|e| e.kind == NEUTRAL_EVENT).collect();
        Ok(Some((events, neutral.last_seq)))
    }
}
