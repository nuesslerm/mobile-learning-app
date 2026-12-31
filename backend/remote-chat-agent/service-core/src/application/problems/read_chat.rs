use crate::application::ports::chats::Chats;
use crate::domain::library::chats::restored;
use remote_chat_agent_core::domain::types::Thread;
use std::sync::Arc;
use super::Problems;
use use_case::blocking::{Handler, Message};

/// A thread of the reader as the phone's chat shows it; none for a thread that is not the reader's or was deleted.
pub struct ReadChat {
    pub thread: String,
}

impl Message for ReadChat {
    type Output = Option<Thread>;
    type Error = String;
}

pub struct ReadChatHandler<'a> {
    problems: &'a Arc<Problems>,
    chats: &'a dyn Chats,
}

impl<'a> ReadChatHandler<'a> {
    pub fn new(problems: &'a Arc<Problems>, chats: &'a dyn Chats) -> Self {
        Self { problems, chats }
    }
}

impl Handler<ReadChat> for ReadChatHandler<'_> {
    fn handle(&mut self, ReadChat { thread }: ReadChat) -> Result<Option<Thread>, String> {
        let library = self.problems.lock();
        let Some(tip) = library.tip(&thread) else {
            return Ok(None);
        };
        Ok(self.chats.thread(&thread)?.and_then(|kept| restored(&library, tip, kept)))
    }
}
