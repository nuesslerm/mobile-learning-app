use super::relay::{target, Refusal};
use rca_exec_channel::Executors;
use serde_json::{json, Value};
use std::sync::Arc;
use use_case::{Handler, Message};

/// Lists the worktrees the executor of a workspace has.
pub struct ListWorktrees {
    pub workspace: String,
}

impl Message for ListWorktrees {
    type Output = Value;
    type Error = Refusal;
}

pub struct ListWorktreesHandler {
    executors: Arc<dyn Executors>,
}

impl ListWorktreesHandler {
    pub fn new(executors: Arc<dyn Executors>) -> Self {
        Self { executors }
    }
}

impl Handler<ListWorktrees> for ListWorktreesHandler {
    async fn handle(&self, ListWorktrees { workspace }: ListWorktrees) -> Result<Value, Refusal> {
        let target = target(self.executors.as_ref(), &workspace)?;
        Ok(target.call(exec_git::GIT_WORKTREE_LIST, json!({})).await?.result)
    }
}
