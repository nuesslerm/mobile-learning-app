use crate::application::ports::chats::Chats;
use crate::application::problems::archive_problem::{ArchiveProblem, ArchiveProblemHandler};
use crate::application::problems::continue_problem::{ContinueProblem, ContinueProblemHandler};
use crate::application::problems::delete_problem::{DeleteProblem, DeleteProblemHandler};
use crate::application::problems::list_chats::{ListChats, ListChatsHandler};
use crate::application::problems::read_chat::{ReadChat, ReadChatHandler};
use crate::application::problems::select_answer::{SelectAnswer, SelectAnswerHandler};
use crate::application::problems::Problems;
use agent_api_proto::Event;
use remote_chat_agent_core::domain::types::{Body, Command, Summary, Thread};
use remote_chat_agent_core::infrastructure::engine::Engine;
use serde_json::{json, Value};
use std::sync::Arc;
use tokio::sync::broadcast;
use use_case::blocking::UseCase;

impl Chats for Engine {
    fn summary(&self, thread: &str) -> Result<Option<Summary>, String> {
        Ok(self.neutral_thread(thread)?.map(|view| view.thread))
    }

    fn thread(&self, thread: &str) -> Result<Option<Thread>, String> {
        self.get_thread(thread)
    }
}

/// The reader's threads as the phone's chat screens ask for them.
pub struct MobileChat {
    problems: Arc<Problems>,
    engine: Arc<Engine>,
}

impl MobileChat {
    pub fn new(problems: Arc<Problems>, engine: Arc<Engine>) -> Self {
        Self { problems, engine }
    }

    pub fn subscribe(&self) -> broadcast::Receiver<Arc<Event>> {
        self.problems.changes()
    }

    pub fn contains(&self, id: &str) -> bool {
        self.problems.lock().tip(id).is_some()
    }

    pub fn select(&self, thread: &str) -> Result<(), String> {
        let id = self.problems.lock().tip(thread).filter(|a| !a.archived).map(|a| a.id.clone());
        match id {
            Some(id) => UseCase::bind(SelectAnswerHandler::new(&self.problems)).run(SelectAnswer { id }),
            None => Ok(()),
        }
    }

    pub fn summaries(&self) -> Vec<Summary> {
        let Ok(rows) = UseCase::bind(ListChatsHandler::new(&self.problems, self.engine.as_ref())).run(ListChats);
        rows
    }

    pub fn thread(&self, id: &str) -> Result<Option<Thread>, String> {
        UseCase::bind(ReadChatHandler::new(&self.problems, self.engine.as_ref())).run(ReadChat { thread: id.into() })
    }

    /// Runs a command on a thread of the reader; none for a thread that is not one.
    pub fn dispatch(&self, command: &Command) -> Option<Result<Value, String>> {
        let id = self.problems.lock().tip(&command.thread_id)?.id.clone();
        let done = match &command.body {
            Body::TurnStart { message_id, text, .. } => {
                let asked = ContinueProblem { thread: command.thread_id.clone(), message: Some(message_id.clone()), text: text.clone() };
                UseCase::bind(ContinueProblemHandler::new(&self.problems)).run(asked).map(drop)
            }
            Body::Archive | Body::Unarchive => {
                let archived = matches!(command.body, Body::Archive);
                UseCase::bind(ArchiveProblemHandler::new(&self.problems)).run(ArchiveProblem { id, archived, already: None })
            }
            Body::Delete => UseCase::bind(DeleteProblemHandler::new(&self.problems)).run(DeleteProblem { id, already: None }),
            _ => Err("Unsupported reader thread command".into()),
        };
        Some(done.map(|()| json!({"commandId": command.command_id, "status": "accepted", "events": []})))
    }
}
