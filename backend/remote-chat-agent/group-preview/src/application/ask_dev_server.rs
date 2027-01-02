use super::failure::Failure;
use agent_api_preview as api;
use exec_proto::Code;
use rca_exec_channel::Executors;
use serde_json::Value;
use std::sync::Arc;
use use_case::{Handler, Message};

/// One method of the dev server family, done by the executor that owns the workspace the params name; the result and the refusal are the executor's.
pub struct AskDevServer {
    pub spec: &'static api::Spec,
    pub params: Value,
}

impl Message for AskDevServer {
    type Output = Value;
    type Error = Failure;
}

pub struct AskDevServerHandler {
    executors: Arc<dyn Executors>,
}

impl AskDevServerHandler {
    pub fn new(executors: Arc<dyn Executors>) -> Self {
        Self { executors }
    }
}

impl Handler<AskDevServer> for AskDevServerHandler {
    async fn handle(&self, AskDevServer { spec, params }: AskDevServer) -> Result<Value, Failure> {
        let workspace = api::workspace_param(&params)?;
        let channel = self.executors.get(&workspace).ok_or_else(|| Failure::new(Code::NoExecutor.as_str(), format!("no executor is attached for workspace {workspace}")))?;
        Ok(channel.call(spec.action, api::executor_args(spec, &params)).await?.result)
    }
}
