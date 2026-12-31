use super::relay::Refusal;
use agent_api_workspace::{code, RemoveResult};
use rca_exec_channel::{Executors, Place};
use std::sync::Arc;
use use_case::{Handler, Message};

/// Forgets a directory workspace; an executor's root and a worktree are not removed this way.
pub struct RemoveWorkspace {
    pub workspace: String,
}

impl Message for RemoveWorkspace {
    type Output = RemoveResult;
    type Error = Refusal;
}

pub struct RemoveWorkspaceHandler {
    executors: Arc<dyn Executors>,
}

impl RemoveWorkspaceHandler {
    pub fn new(executors: Arc<dyn Executors>) -> Self {
        Self { executors }
    }
}

impl Handler<RemoveWorkspace> for RemoveWorkspaceHandler {
    async fn handle(&self, RemoveWorkspace { workspace }: RemoveWorkspace) -> Result<RemoveResult, Refusal> {
        if self.executors.owner(&workspace).is_none() {
            return Err(Refusal::new(code::UNKNOWN_WORKSPACE, format!("no workspace {workspace}")));
        }
        let place = self.executors.place(&workspace);
        if place.worktree.is_some() {
            return Err(Refusal::new(code::NOT_REMOVABLE, format!("{workspace} is a worktree: remove it with worktree.remove")));
        }
        let attached = self.executors.owner(&workspace).is_some_and(|owner| self.executors.executors().contains(&owner));
        if place == Place::default() && attached {
            return Err(Refusal::new(code::NOT_REMOVABLE, format!("{workspace} is an executor's root workspace")));
        }
        let removed = self.executors.remove_workspace(&workspace);
        Ok(RemoveResult { workspace, removed })
    }
}
