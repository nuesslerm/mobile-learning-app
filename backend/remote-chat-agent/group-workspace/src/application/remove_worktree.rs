use super::relay::{worktree_of, Refusal};
use super::setup::Runs;
use agent_api_workspace::worktrees::RemoveParams;
use agent_api_workspace::RemoveResult;
use rca_exec_channel::Executors;
use serde_json::json;
use std::sync::Arc;
use use_case::{Handler, Message};

/// Removes a worktree at its executor, stops its setup and forgets the workspace.
pub struct RemoveWorktree(pub RemoveParams);

impl Message for RemoveWorktree {
    type Output = RemoveResult;
    type Error = Refusal;
}

pub struct RemoveWorktreeHandler {
    executors: Arc<dyn Executors>,
    runs: Arc<Runs>,
}

impl RemoveWorktreeHandler {
    pub fn new(executors: Arc<dyn Executors>, runs: Arc<Runs>) -> Self {
        Self { executors, runs }
    }
}

impl Handler<RemoveWorktree> for RemoveWorktreeHandler {
    async fn handle(&self, RemoveWorktree(p): RemoveWorktree) -> Result<RemoveResult, Refusal> {
        let name = worktree_of(self.executors.as_ref(), &p.workspace)?;
        let route = self.executors.route_worktree(&p.workspace)?;
        let mut args = json!({"name": name});
        if p.force {
            args["force"] = json!(true);
        }
        match route.channel.call(exec_git::GIT_WORKTREE_REMOVE, args).await {
            // The checkout can be gone even if the previous removal lost its acknowledgement.
            Ok(_) => {}
            Err(error) if error.code() == exec_proto::Code::NotFound.as_str() => {}
            Err(error) => return Err(error.into()),
        }
        if let Some(run) = self.runs.remove(&p.workspace) {
            run.cancel();
        }
        let removed = self.executors.remove_workspace(&p.workspace);
        Ok(RemoveResult { workspace: p.workspace, removed })
    }
}
