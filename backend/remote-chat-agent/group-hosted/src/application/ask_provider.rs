use super::account::account_channel;
use super::refusal::{channel_of, Refused};
use agent_api_hosted::{self as api, Spec};
use rca_exec_channel::Executors;
use serde_json::Value;
use std::sync::Arc;
use use_case::{Handler, Message};

/// One method that is one action of the provider's CLI at an executor; the result and the refusal are the executor's.
pub struct AskProvider {
    pub spec: &'static Spec,
    pub params: Value,
}

impl Message for AskProvider {
    type Output = Value;
    type Error = Refused;
}

pub struct AskProviderHandler {
    executors: Arc<dyn Executors>,
}

impl AskProviderHandler {
    pub fn new(executors: Arc<dyn Executors>) -> Self {
        Self { executors }
    }
}

impl Handler<AskProvider> for AskProviderHandler {
    async fn handle(&self, AskProvider { spec, params }: AskProvider) -> Result<Value, Refused> {
        relay(&self.executors, spec, &params).await
    }
}

/// The executor's answer to the one action of `spec`, asked with the params it forwards: the workspace's own executor, or with no workspace
/// (for a method whose scope allows it) an executor whose CLI is signed in to the provider.
pub(crate) async fn relay(executors: &Arc<dyn Executors>, spec: &Spec, params: &Value) -> Result<Value, Refused> {
    let channel = match api::workspace_param(params) {
        Ok(workspace) => channel_of(executors, &workspace)?,
        Err(e) if !api::runs_without_workspace(spec, params) => return Err(e.into()),
        Err(_) => account_channel(executors, spec, params).await?,
    };
    let action = spec.actions[0];
    Ok(channel.call(action, api::executor_args(spec, action, params)).await?.result)
}
