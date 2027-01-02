use super::relay::{executor_args, target, Refusal};
use agent_api_proto::Method;
use agent_api_workspace::FileParams;
use rca_exec_channel::Executors;
use serde_json::Value;
use std::sync::Arc;
use use_case::{Handler, Message};

/// One file method of the contract, done by the executor of its workspace; the result is the executor's, unchanged.
pub struct AskFiles {
    pub method: Method,
    /// The executor action of the method.
    pub action: &'static str,
    pub params: FileParams,
}

impl Message for AskFiles {
    type Output = Value;
    type Error = Refusal;
}

pub struct AskFilesHandler {
    executors: Arc<dyn Executors>,
}

impl AskFilesHandler {
    pub fn new(executors: Arc<dyn Executors>) -> Self {
        Self { executors }
    }
}

impl Handler<AskFiles> for AskFilesHandler {
    async fn handle(&self, AskFiles { method, action, params }: AskFiles) -> Result<Value, Refusal> {
        let target = target(self.executors.as_ref(), &params.workspace)?;
        let args = executor_args(method, params, &target.place)?;
        Ok(target.call(action, args).await?.result)
    }
}
