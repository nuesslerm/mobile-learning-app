use rca_group_agent::ThreadEngine;
use std::convert::Infallible;
use super::Journal;
use use_case::blocking::{Handler, Message};

/// Makes a journal entry about a thread, under the thread's title and workspace.
pub struct PostNotification {
    pub thread: String,
    pub cause: &'static str,
    pub body: String,
}

impl Message for PostNotification {
    type Output = ();
    type Error = Infallible;
}

pub struct PostNotificationHandler<'a> {
    journal: &'a Journal,
    engine: &'a dyn ThreadEngine,
}

impl<'a> PostNotificationHandler<'a> {
    pub fn new(journal: &'a Journal, engine: &'a dyn ThreadEngine) -> Self {
        Self { journal, engine }
    }
}

impl Handler<PostNotification> for PostNotificationHandler<'_> {
    fn handle(&mut self, PostNotification { thread, cause, body }: PostNotification) -> Result<(), Infallible> {
        let view = self.engine.get(&thread).ok().flatten();
        let title = view.as_ref().map(|v| v.title.as_str()).filter(|t| !t.is_empty()).unwrap_or("Agent");
        self.journal.post(cause, title, &body, Some(&thread), view.as_ref().and_then(|v| v.workspace.as_deref()));
        Ok(())
    }
}
