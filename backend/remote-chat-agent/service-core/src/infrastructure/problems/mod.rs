//! The front doors of the problem reader (`application::problems`): its own group for the desktop reader, the thread groups with the reader's threads
//! in them, and the phone's chat.
mod chat_lifecycle;
mod chat_threads;
mod group;
mod mobile_chat;
mod opencode_generation;
#[cfg(test)]
mod tests;

pub use crate::application::ports::generation::Generation;
pub use crate::application::problems::models::Models;
pub use crate::application::problems::Problems;
pub use chat_lifecycle::ChatLifecycle;
pub use chat_threads::ChatThreads;
pub use group::ProblemGroup;
pub use mobile_chat::MobileChat;
