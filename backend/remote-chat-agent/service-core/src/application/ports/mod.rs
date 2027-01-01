//! The service's bundle of ports: `main` fills `Ports` with the real clients from `infrastructure`; the flow tests fill it with in-process
//! doubles. The traits live in `remote-chat-agent-core` and beside this file.

pub mod chats;
pub mod environment;
pub mod generation;
pub mod models;
pub mod opencode_client;
pub mod panes;
pub mod runs;
pub mod thread_turns;

use async_trait::async_trait;
use environment::Environment;
use opencode_client::Client;
use remote_chat_agent_core::infrastructure::orchestrator::Orchestrator;
use serde_json::Value;
use remote_chat_agent_core::application::ports::{Commands, Ledgers, Outbound, WorkspaceFiles};
use std::sync::Arc;

#[derive(Clone)]
pub struct Ports {
    /// opencode as every use case asks it: the port, the clock and the environment it reads.
    pub client: Client,
    /// The engine behind the thread view, `/api/control` and `/api/question`.
    pub orch: Arc<Orchestrator>,
    /// opencode as the routes that name a session directly use it.
    pub gateway: Arc<dyn Gateway>,
    pub commands: Arc<dyn Commands>,
    pub outbound: Arc<dyn Outbound>,
    pub ledgers: Arc<dyn Ledgers>,
    pub files: Arc<dyn WorkspaceFiles>,
    /// The files and commands of the one-shot ladder: the service's own, or an executor's when one answers its asks.
    pub ask_files: Arc<dyn WorkspaceFiles>,
    pub ask_commands: Arc<dyn Commands>,
    /// The host of a one-shot run's attempts.
    pub hosts: Arc<dyn runs::RunHosts>,
    /// Which models a one-shot run is put to.
    pub models: Arc<dyn models::ModelTables>,
    pub env: Arc<dyn Environment>,
    /// Text out of the PDFs, Word documents and pictures the routes and attachments read.
    pub documents: Arc<dyn remote_chat_agent_core::application::ports::DocumentText>,
    /// The words in a recording.
    pub speech: Arc<dyn remote_chat_agent_core::application::ports::SpeechToText>,
}

/// What the routes that name an opencode session directly ask of it.
#[async_trait]
pub trait Gateway: Send + Sync {
    /// The question the user answered, to opencode by request id and directory (the route has no thread to take them from).
    async fn question_reply(&self, request_id: &str, directory: &str, answers: &Value) -> Result<(), String>;
    async fn session_abort(&self, session_id: &str, directory: &str) -> Result<(), String>;
    /// A prompt that is queued behind the running turn (`deferred`) or injected into it (`immediate`).
    async fn session_prompt(&self, session_id: &str, directory: &str, text: &str, delivery: &str) -> Result<(), String>;
}

/// The service's time in milliseconds since the epoch.
pub trait ActivityClock: Send + Sync {
    fn now_ms(&self) -> u64;
}
