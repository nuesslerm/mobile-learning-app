use crate::domain::queries;
use std::sync::Arc;
use super::{neutral_view, NeutralView, Threads};
use use_case::blocking::{Handler, Message};

/// The family a thread was forked into.
pub struct ReadFamily {
    pub thread: String,
}

impl Message for ReadFamily {
    /// The root and the live threads under it, the oldest first; no root and no threads for a thread nobody created.
    type Output = (Option<String>, Vec<NeutralView>);
    type Error = String;
}

pub struct ReadFamilyHandler {
    threads: Arc<Threads>,
}

impl ReadFamilyHandler {
    pub fn new(threads: Arc<Threads>) -> Self {
        Self { threads }
    }
}

impl Handler<ReadFamily> for ReadFamilyHandler {
    fn handle(&mut self, ReadFamily { thread }: ReadFamily) -> Result<(Option<String>, Vec<NeutralView>), String> {
        let mut st = self.threads.lock();
        self.threads.hydrate_all(&mut st)?;
        self.threads.hydrate(&mut st, &thread)?;
        let (root, members) = queries::family(&st.model, &thread);
        Ok((root, members.iter().filter_map(|id| neutral_view(&st, id)).collect()))
    }
}
