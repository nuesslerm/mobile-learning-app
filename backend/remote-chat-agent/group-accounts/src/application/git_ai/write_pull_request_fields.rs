use super::worktree::Worktree;
use crate::application::failure::Failure;
use crate::application::ports::{ModelApi, ModelError};
use crate::domain::prompts::{pull_request_prompt, read_pull_request_fields};
use agent_api_git::ai::{code, PullRequestParams};
use rca_exec_channel::Executors;
use serde_json::{json, Value};
use std::sync::Arc;
use use_case::{Handler, Message};

/// Asks a model for the title, the body and the draft flag of a branch's pull request.
pub struct WritePullRequestFields(pub PullRequestParams);

pub struct PullRequestFields {
    pub base: String,
    pub title: String,
    pub body: String,
    pub draft: bool,
    pub model: String,
}

impl Message for WritePullRequestFields {
    type Output = PullRequestFields;
    type Error = Failure;
}

pub struct WritePullRequestFieldsHandler {
    executors: Arc<dyn Executors>,
    models: Arc<dyn ModelApi>,
}

impl WritePullRequestFieldsHandler {
    pub fn new(executors: Arc<dyn Executors>, models: Arc<dyn ModelApi>) -> Self {
        Self { executors, models }
    }
}

impl Handler<WritePullRequestFields> for WritePullRequestFieldsHandler {
    async fn handle(&self, WritePullRequestFields(p): WritePullRequestFields) -> Result<PullRequestFields, Failure> {
        let worktree = Worktree::of(self.executors.as_ref(), &p.workspace)?;
        let compared = worktree.ask(exec_git::GIT_COMPARE, json!({ "base": p.base, "head": "HEAD", "limit": 30 })).await?;
        let merge_base = compared.get("merge_base").and_then(Value::as_str).filter(|m| !m.is_empty());
        let commits = compared.get("commits").and_then(Value::as_array).cloned().unwrap_or_default();
        let (Some(merge_base), false) = (merge_base, commits.is_empty()) else {
            return Err(Failure::new(code::NO_BRANCH_CHANGES, format!("the branch has no commit that {} lacks", p.base)));
        };
        let patch = worktree.ask(exec_git::GIT_DIFF, json!({ "base": merge_base, "head": "HEAD" })).await?;
        let patch = patch.get("diff").and_then(Value::as_str).unwrap_or_default();
        let subjects: Vec<String> = commits.iter().map(|c| format!("- {}", c.get("subject").and_then(Value::as_str).unwrap_or_default())).collect();
        let files: Vec<String> = compared.get("files").and_then(Value::as_array).into_iter().flatten().map(|f| format!("{} {} (+{} -{})", f["status"].as_str().unwrap_or("changed"), f["path"].as_str().unwrap_or_default(), f["additions"], f["deletions"])).collect();
        let completed = self.models.complete(pull_request_prompt(&p, &subjects.join("\n"), &files.join("\n"), patch)).await?;
        let (title, body, draft) = read_pull_request_fields(&completed.text).ok_or_else(|| ModelError::Unavailable("the model did not answer a title, a body and a draft flag as JSON".into()))?;
        Ok(PullRequestFields { base: p.base, title, body, draft, model: completed.model })
    }
}
