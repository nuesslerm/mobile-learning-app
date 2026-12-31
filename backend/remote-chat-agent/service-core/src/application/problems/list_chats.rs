use crate::application::ports::chats::Chats;
use crate::domain::library::chats::{firsts, summarised};
use remote_chat_agent_core::domain::types::Summary;
use std::convert::Infallible;
use std::sync::Arc;
use super::Problems;
use use_case::blocking::{Handler, Message};

/// The reader's threads as rows of the phone's chat list; one the engine cannot read is left out.
pub struct ListChats;

impl Message for ListChats {
    type Output = Vec<Summary>;
    type Error = Infallible;
}

pub struct ListChatsHandler<'a> {
    problems: &'a Arc<Problems>,
    chats: &'a dyn Chats,
}

impl<'a> ListChatsHandler<'a> {
    pub fn new(problems: &'a Arc<Problems>, chats: &'a dyn Chats) -> Self {
        Self { problems, chats }
    }
}

impl Handler<ListChats> for ListChatsHandler<'_> {
    fn handle(&mut self, ListChats: ListChats) -> Result<Vec<Summary>, Infallible> {
        let library = self.problems.lock();
        let rows = firsts(&library).filter_map(|first| match self.chats.summary(&first.thread) {
            Ok(summary) => summarised(&library, first, summary?),
            Err(error) => {
                tracing::warn!(event = "reader.thread_summary_failed", %error);
                None
            }
        });
        Ok(rows.collect())
    }
}
