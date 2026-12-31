use agent_api_browser::{self as api, code as browser_code, message};
use agent_api_proto::code;
use exec_proto::Code;
use rca_exec_channel::remote::RemoteError;
use rca_exec_channel::Executors;
use serde_json::Value;
use std::sync::Arc;
use use_case::{Handler, Message};

/// One method of the contract on a page, done by the executor of the workspace the params name.
pub struct UsePage {
    pub spec: &'static api::Spec,
    pub params: Value,
}

impl Message for UsePage {
    type Output = Value;
    /// The code and the message.
    type Error = (String, String);
}

pub struct UsePageHandler {
    executors: Arc<dyn Executors>,
    enabled: bool,
}

impl UsePageHandler {
    pub fn new(executors: Arc<dyn Executors>, enabled: bool) -> Self {
        Self { executors, enabled }
    }
}

impl Handler<UsePage> for UsePageHandler {
    async fn handle(&self, UsePage { spec, params }: UsePage) -> Result<Value, (String, String)> {
        if !self.enabled {
            return Err((browser_code::BROWSER_DISABLED.to_string(), message::DISABLED.to_string()));
        }
        let workspace = api::workspace_param(&params).map_err(|e| (code::INVALID_PARAMS.to_string(), e.0))?;
        let channel = self.executors.get(&workspace).ok_or_else(|| (Code::NoExecutor.as_str().to_string(), format!("no executor is attached for workspace {workspace}")))?;
        channel.call(spec.action, api::executor_args(spec, &params, &workspace)).await.map(|out| out.result).map_err(|e: RemoteError| (e.code().to_string(), e.message().to_string()))
    }
}
