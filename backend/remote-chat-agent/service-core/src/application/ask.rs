//! One question to a model through the ladder: what the voice planner, the Tamil check and the image description ask. It names a shape
//! and a deadline, never an opencode agent, tool map or held session, so any model and any agent CLI the ladder reaches can answer.

use super::opencode_client::Client;
use super::runs::{self, AttachedFile, Request, RunHosts};
use remote_chat_agent_core::application::ports::{Commands, IdSource, Ledgers, WorkspaceFiles};
use serde_json::Value;
use std::sync::Arc;
use std::time::Duration;
use tokio::runtime::Handle;

pub struct Question {
    pub prompt: String,
    pub files: Vec<AttachedFile>,
    /// Staged paths the prompt carries as file parts, so a model that sees reads them without a tool call.
    pub attach: Vec<String>,
    pub shape: String,
    pub models: Vec<String>,
    pub caller: String,
    pub deadline: Duration,
}

#[derive(Debug)]
pub struct Answer {
    pub text: String,
    pub model: Option<String>,
    pub usage: Option<Value>,
    pub attempts: usize,
}

#[derive(Debug)]
pub enum AskFailure {
    /// The deadline passed before the ladder answered.
    Timeout,
    /// The request could not start (staging, the cooldown ledger).
    Refused(String),
    /// Every rung failed, or the one that answered said nothing.
    Failed(String),
}

impl AskFailure {
    pub fn message(&self) -> String {
        match self {
            Self::Timeout => "no answer within the deadline".into(),
            Self::Refused(why) | Self::Failed(why) => why.clone(),
        }
    }
}

#[derive(Clone)]
pub struct Ask {
    client: Client,
    commands: Arc<dyn Commands>,
    ledgers: Arc<dyn Ledgers>,
    files: Arc<dyn WorkspaceFiles>,
    hosts: Arc<dyn RunHosts>,
    ids: Arc<dyn IdSource>,
}

impl Ask {
    pub fn new(client: Client, commands: Arc<dyn Commands>, ledgers: Arc<dyn Ledgers>, files: Arc<dyn WorkspaceFiles>, hosts: Arc<dyn RunHosts>, ids: Arc<dyn IdSource>) -> Self {
        Self { client, commands, ledgers, files, hosts, ids }
    }

    pub async fn ask(&self, question: Question) -> Result<Answer, AskFailure> {
        let me = self.clone();
        let handle = Handle::current();
        let request = Request { prompt: question.prompt, files: question.files, attach: question.attach, shape: Some(question.shape), models: question.models, caller: Some(question.caller), ..Request::default() };
        let work = tokio::task::spawn_blocking(move || runs::run(&handle, &me.client, me.commands.as_ref(), me.ledgers.as_ref(), &me.files, me.hosts.as_ref(), &request, me.ids.as_ref()));
        let joined = tokio::time::timeout(question.deadline, work).await.map_err(|_| AskFailure::Timeout)?;
        let result = joined.map_err(|e| AskFailure::Failed(e.to_string()))?.map_err(|r| match r {
            runs::Refused::Invalid(why) | runs::Refused::Ledger(why) => AskFailure::Refused(why),
        })?;
        answer(&result)
    }
}

fn answer(result: &Value) -> Result<Answer, AskFailure> {
    let attempts = result["attempts"].as_array().map_or(0, Vec::len);
    if result["ok"] != Value::Bool(true) {
        let last = result["lastOutput"]["error"]["message"].as_str().unwrap_or("every model on the ladder failed");
        return Err(AskFailure::Failed(last.to_string()));
    }
    let text = result["output"]["text"].as_str().unwrap_or_default().trim().to_string();
    if text.is_empty() {
        return Err(AskFailure::Failed("the model returned no text".into()));
    }
    let model = result["attempt"]["choice"]["model"].as_str().map(str::to_string);
    Ok(Answer { text, model, usage: result.get("usage").cloned(), attempts })
}
