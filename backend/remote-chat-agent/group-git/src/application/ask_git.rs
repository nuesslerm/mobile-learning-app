use super::refusal::{aimed, Refusal};
use agent_api_git as api;
use rca_exec_channel::Executors;
use serde_json::Value;
use std::sync::Arc;
use use_case::{Handler, Message};

/// One request method of the contract, done by the git of the executor that owns the workspace the params name.
pub struct AskGit {
    pub spec: &'static api::Spec,
    pub params: Value,
}

impl Message for AskGit {
    type Output = Value;
    type Error = Refusal;
}

pub struct AskGitHandler {
    executors: Arc<dyn Executors>,
}

impl AskGitHandler {
    pub fn new(executors: Arc<dyn Executors>) -> Self {
        Self { executors }
    }
}

impl Handler<AskGit> for AskGitHandler {
    async fn handle(&self, AskGit { spec, params }: AskGit) -> Result<Value, Refusal> {
        let workspace = api::workspace_param(&params)?;
        let (channel, args) = aimed(self.executors.as_ref(), &workspace, api::executor_args(spec, &params))?;
        Ok(channel.call(spec.action, args).await?.result)
    }
}
