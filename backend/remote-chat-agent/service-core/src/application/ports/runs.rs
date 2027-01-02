//! One-shot runs: what one is asked with, and the host that answers its attempts.
use super::opencode_client::Client;
use super::thread_turns::Usage;
use async_trait::async_trait;
use rca_ladder::run::RunHost;
use rca_ladder::store::CooldownStore;
use remote_chat_agent_core::application::ports::{Commands, WorkspaceFiles};
use serde_json::Value;
use std::path::PathBuf;
use tokio::runtime::Handle;

/// A file a caller sends along with its prompt, for a run that has no checkout to read: a path relative to the staging directory.
pub struct AttachedFile {
    pub path: String,
    pub content: Vec<u8>,
}

/// Why a run did not answer.
#[derive(Debug)]
pub enum Refused {
    /// The request cannot be staged.
    Invalid(String),
    /// The shared cooldown ledger cannot be used.
    Ledger(String),
    /// The run stopped before it answered.
    Stopped(String),
}

#[derive(Default)]
pub struct Request {
    pub prompt: String,
    /// Absent: the run gets a staging directory holding `files`.
    pub cwd: Option<String>,
    pub files: Vec<AttachedFile>,
    pub shape: Option<String>,
    pub models: Vec<String>,
    pub cli: Option<String>,
    /// Who asked, for the run log's `caller` column (default `dispatch`).
    pub caller: Option<String>,
    /// An opencode session to continue: its staging directory (kept for a day) and its conversation, whichever model answers.
    pub session: Option<String>,
    /// An opencode agent defined in the server's config, which sets the tools the model may use.
    pub agent: Option<String>,
    /// The model variant (reasoning effort).
    pub variant: Option<String>,
    /// The title of the session the run creates.
    pub title: Option<String>,
    /// `opencode run --auto`: approve what opencode would ask (env files, other directories, repeated calls). False rejects those; edits and
    /// commands are allowed either way, and what a run changed comes back.
    pub auto: bool,
    /// Staged paths the prompt carries as file parts (`opencode run -f`): the model sees them without a tool call.
    pub attach: Vec<String>,
    /// `opencode run --command`: a project command run with the prompt as its arguments.
    pub command: Option<String>,
}

/// What a run hands the host that answers its attempts: everything one run reads, and nothing it opens itself.
pub struct HostSetup<'a> {
    /// The runtime the blocking run calls back into for its network and process work.
    pub runtime: &'a Handle,
    pub client: &'a Client,
    pub commands: &'a dyn Commands,
    pub fs: &'a dyn WorkspaceFiles,
    pub prompt: String,
    pub cwd: String,
    /// The paths a run changed in the directory staged for it, which is no checkout `git diff` could tell them from; absent when the
    /// caller named its own, and for a question whose every file is attached to it.
    pub staged: Option<&'a dyn Fn() -> Vec<String>>,
    pub pinned_cli: Option<String>,
    /// `AGENT_CLI`: the CLI a model of no known provider runs on.
    pub ledger: Box<dyn CooldownStore>,
    pub run_log_path: PathBuf,
    pub session: Option<String>,
    pub agent: Option<String>,
    pub variant: Option<String>,
    pub title: Option<String>,
    pub auto: bool,
    pub attach: Vec<String>,
    pub command: Option<String>,
}

/// The ladder's `RunHost` plus what the result reports of each attempt that ran.
pub trait AttemptHost: RunHost {
    /// The `git diff --stat` after the attempt.
    fn diff(&self, attempt: usize) -> Option<String>;
    /// The opencode session of an attempt that answered.
    fn session(&self, attempt: usize) -> Option<String>;
    /// The turn as `opencode run --format json` prints it.
    fn events(&self, attempt: usize) -> Option<Vec<Value>>;
    fn usage(&self, attempt: usize) -> Option<Usage>;
}

/// Opens the host of one run; `remote-chat-agent-host` implements it.
pub trait RunHosts: Send + Sync {
    fn open<'a>(&self, setup: HostSetup<'a>) -> Box<dyn AttemptHost + 'a>;
}

/// Runs one request down the ladder.
#[async_trait]
pub trait RunsPort: Send + Sync {
    async fn ask(&self, request: Request) -> Result<Value, Refused>;
}
