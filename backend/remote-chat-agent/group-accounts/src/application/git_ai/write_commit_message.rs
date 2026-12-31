use super::worktree::Worktree;
use crate::application::failure::Failure;
use crate::application::ports::{ModelApi, ModelError};
use crate::domain::prompts::{commit_message_prompt, tidy_message, Completed};
use agent_api_git::ai::{code, GenerateParams};
use rca_exec_channel::Executors;
use serde_json::{json, Value};
use std::sync::Arc;
use use_case::{Handler, Message};

/// Asks a model for the message of a workspace's change.
pub struct WriteCommitMessage(pub GenerateParams);

impl Message for WriteCommitMessage {
    type Output = Completed;
    type Error = Failure;
}

pub struct WriteCommitMessageHandler {
    executors: Arc<dyn Executors>,
    models: Arc<dyn ModelApi>,
}

impl WriteCommitMessageHandler {
    pub fn new(executors: Arc<dyn Executors>, models: Arc<dyn ModelApi>) -> Self {
        Self { executors, models }
    }
}

impl Handler<WriteCommitMessage> for WriteCommitMessageHandler {
    async fn handle(&self, WriteCommitMessage(p): WriteCommitMessage) -> Result<Completed, Failure> {
        let worktree = Worktree::of(self.executors.as_ref(), &p.workspace)?;
        let diff = worktree.ask(exec_git::GIT_DIFF, json!({ "staged": p.staged })).await?;
        let diff = diff.get("diff").and_then(Value::as_str).unwrap_or_default();
        if diff.trim().is_empty() {
            return Err(Failure::new(code::NOTHING_TO_COMMIT, if p.staged { "nothing is staged" } else { "the working tree has no change" }));
        }
        let Completed { text, model } = self.models.complete(commit_message_prompt(diff, p.style)).await?;
        let text = tidy_message(&text).ok_or_else(|| ModelError::Unavailable("the model answered with no message".into()))?;
        Ok(Completed { text, model })
    }
}
