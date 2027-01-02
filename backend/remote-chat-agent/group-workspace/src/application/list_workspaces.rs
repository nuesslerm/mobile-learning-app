use agent_api_workspace::ListResult;
use rca_exec_channel::Executors;
use std::convert::Infallible;
use std::sync::Arc;
use use_case::{Handler, Message};

/// Lists the workspaces the attached executors serve.
pub struct ListWorkspaces;

impl Message for ListWorkspaces {
    type Output = ListResult;
    type Error = Infallible;
}

pub struct ListWorkspacesHandler {
    executors: Arc<dyn Executors>,
}

impl ListWorkspacesHandler {
    pub fn new(executors: Arc<dyn Executors>) -> Self {
        Self { executors }
    }
}

impl Handler<ListWorkspaces> for ListWorkspacesHandler {
    async fn handle(&self, _: ListWorkspaces) -> Result<ListResult, Infallible> {
        Ok(ListResult { workspaces: self.executors.workspaces() })
    }
}
