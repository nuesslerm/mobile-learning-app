use super::relay::{not_added, taken, Refusal};
use agent_api_workspace::{CreateParams, CreateResult};
use rca_exec_channel::{Executors, Place};
use std::sync::Arc;
use use_case::{Handler, Message};

/// Records a directory below an executor's root as a workspace of its own. The directory is not looked at: a file method that names one that is
/// not there is answered by the executor.
pub struct CreateWorkspace(pub CreateParams);

impl Message for CreateWorkspace {
    type Output = CreateResult;
    type Error = Refusal;
}

pub struct CreateWorkspaceHandler {
    executors: Arc<dyn Executors>,
}

impl CreateWorkspaceHandler {
    pub fn new(executors: Arc<dyn Executors>) -> Self {
        Self { executors }
    }
}

impl Handler<CreateWorkspace> for CreateWorkspaceHandler {
    async fn handle(&self, CreateWorkspace(p): CreateWorkspace) -> Result<CreateResult, Refusal> {
        if self.executors.owner(&p.workspace).is_some() {
            return Err(taken(&p.workspace));
        }
        let route = self.executors.route_new(p.executor.as_deref())?;
        let place = Place::directory(&p.path).map_err(Refusal::invalid)?;
        let path = place.prefix.clone().unwrap_or_default();
        self.executors.add_workspace_at(&route.executor, &p.workspace, place).map_err(not_added)?;
        Ok(CreateResult { workspace: p.workspace, executor: route.executor, path })
    }
}
