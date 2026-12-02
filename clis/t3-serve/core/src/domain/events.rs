//! The event vocabulary of the history: what a thread records and what a runtime asks and answers.
use serde_json::Value;


pub type Millis = i64;

#[derive(Debug, Clone, PartialEq)]
pub struct StoredEvent {
    pub sequence: u64,
    /// `event:thread:<thread>:command:<command>:<uuid>` for a thread's event: the id the thread stream carries.
    pub event_id: String,
    pub kind: String,
    pub thread_id: Option<String>,
    pub project_id: Option<String>,
    pub occurred_at: Millis,
    pub payload: Value,
}

#[derive(Debug, Clone)]
pub struct EventDraft {
    pub event_id: String,
    pub kind: String,
    pub thread_id: Option<String>,
    pub project_id: Option<String>,
    pub occurred_at: Millis,
    pub payload: Value,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Finish {
    Completed,
    Interrupted,
    Failed,
}

/// What a thread's log says happened, neutral of any provider's own wire. `Other` is what t3 shows nothing of yet (usage, plans, file
/// changes).
#[derive(Debug, Clone, PartialEq)]
pub enum AgentEventKind {
    TurnStarted,
    /// The user's own message, which t3 recorded itself when it was sent.
    UserMessage { text: String, attachments: Vec<(String, String)> },
    Text(String),
    Reasoning(String),
    ToolStarted { id: String, name: String, input: Value },
    ToolOutput { id: String, data: String },
    ToolFinished { id: String, ok: bool },
    Request(RuntimeRequestEvent),
    Failure(String),
    TurnFinished(Finish),
    Other,
}

#[derive(Debug, Clone, PartialEq)]
pub enum RuntimeRequestEvent {
    Approval { id: String, tool: String, args: Value },
    Question { id: String, prompt: String, options: Vec<String> },
    Closed { id: String, response: RuntimeResponse },
}

#[derive(Debug, Clone, PartialEq)]
pub enum RuntimeResponse {
    Approval(&'static str),
    Answer(String),
    Dismissed,
}
