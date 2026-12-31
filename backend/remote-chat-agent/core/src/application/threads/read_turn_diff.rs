use std::sync::Arc;
use super::Threads;
use use_case::blocking::{Handler, Message};

/// What a turn changed, as the diff the agent reported.
pub struct ReadTurnDiff {
    pub thread: String,
    pub turn: String,
}

impl Message for ReadTurnDiff {
    type Output = Option<String>;
    type Error = String;
}

pub struct ReadTurnDiffHandler {
    threads: Arc<Threads>,
}

impl ReadTurnDiffHandler {
    pub fn new(threads: Arc<Threads>) -> Self {
        Self { threads }
    }
}

impl Handler<ReadTurnDiff> for ReadTurnDiffHandler {
    fn handle(&mut self, ReadTurnDiff { thread, turn }: ReadTurnDiff) -> Result<Option<String>, String> {
        let mut st = self.threads.lock();
        self.threads.hydrate(&mut st, &thread)?;
        Ok(st.model.turn_diffs.get(&turn).cloned())
    }
}
