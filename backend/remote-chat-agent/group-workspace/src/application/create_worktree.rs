use super::relay::{not_added, taken, value, Refusal};
use super::setup::{self, Runs};
use agent_api_workspace::worktrees::{CreateParams, CreateResult};
use exec_git::WorktreeAdded;
use rca_exec_channel::{Executors, Place};
use serde_json::{json, Value};
use std::sync::Arc;
use use_case::{Handler, Message};

/// Makes a worktree at the executor of a repository's workspace, records it as a workspace of its own, and starts its setup commands.
pub struct CreateWorktree(pub CreateParams);

impl Message for CreateWorktree {
    type Output = Value;
    type Error = Refusal;
}

pub struct CreateWorktreeHandler {
    executors: Arc<dyn Executors>,
    runs: Arc<Runs>,
}

impl CreateWorktreeHandler {
    pub fn new(executors: Arc<dyn Executors>, runs: Arc<Runs>) -> Self {
        Self { executors, runs }
    }
}

impl Handler<CreateWorktree> for CreateWorktreeHandler {
    async fn handle(&self, CreateWorktree(p): CreateWorktree) -> Result<Value, Refusal> {
        if self.executors.place(&p.workspace).worktree.is_some() {
            return Err(Refusal::invalid(format!("{} is a worktree: name the repository's workspace", p.workspace)));
        }
        let route = self.executors.route_worktree(&p.workspace)?;
        if self.executors.owner(&p.worktree).is_some() {
            return Err(taken(&p.worktree));
        }
        let mut args = json!({"name": p.worktree, "branch": p.branch});
        if let Some(base) = &p.base {
            args["base"] = json!(base);
        }
        let done = route.channel.call(exec_git::GIT_WORKTREE_ADD, args).await?;
        let added: WorktreeAdded = serde_json::from_value(done.result).map_err(|e| Refusal::new("BAD_RESULT", format!("the executor's worktree result is not the contract's: {e}")))?;
        let place = Place { prefix: Some(added.path.clone()), worktree: Some(p.worktree.clone()) };
        self.executors.add_workspace_at(&route.executor, &p.worktree, place).map_err(not_added)?;
        let mut started = false;
        let mut setup_error = None;
        if !p.setup.is_empty() {
            let run = setup::start(route.channel.clone(), &p.worktree, &p.worktree, &p.setup).await;
            match run.first() {
                Some(first) if first.kind == "setup.started" => started = true,
                Some(first) => setup_error = first.data.get("error").map(|e| e["message"].as_str().unwrap_or("the setup did not start").to_string()),
                None => setup_error = Some("the executor did not start the setup in time".into()),
            }
            self.runs.insert(p.worktree.clone(), run);
        }
        let mut result = value(&CreateResult { workspace: p.worktree, repo: p.workspace, executor: route.executor, path: added.path, branch: added.branch, head: added.head, setup: started })?;
        if let Some(error) = setup_error {
            result["setup_error"] = json!(error);
        }
        Ok(result)
    }
}
