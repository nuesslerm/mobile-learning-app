//! The threads of the reader as the chat engine keeps them.
use remote_chat_agent_core::domain::types::{Summary, Thread};

pub trait Chats: Send + Sync {
    fn summary(&self, thread: &str) -> Result<Option<Summary>, String>;
    fn thread(&self, thread: &str) -> Result<Option<Thread>, String>;
}
