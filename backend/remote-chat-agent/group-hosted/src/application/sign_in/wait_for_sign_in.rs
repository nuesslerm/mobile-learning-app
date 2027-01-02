use super::{flow, provider};
use crate::application::ports::HostCredentials;
use crate::application::refusal::{channel_of, Refused};
use rca_exec_channel::Executors;
use serde_json::Value;
use std::sync::Arc;
use use_case::{Handler, Message};

/// Waits a while for a sign-in in progress and says how it stands.
pub struct WaitForSignIn {
    pub workspace: String,
    pub params: Value,
}

impl Message for WaitForSignIn {
    type Output = Value;
    type Error = Refused;
}

pub struct WaitForSignInHandler {
    executors: Arc<dyn Executors>,
    credentials: Arc<dyn HostCredentials>,
}

impl WaitForSignInHandler {
    pub fn new(executors: Arc<dyn Executors>, credentials: Arc<dyn HostCredentials>) -> Self {
        Self { executors, credentials }
    }
}

impl Handler<WaitForSignIn> for WaitForSignInHandler {
    async fn handle(&self, WaitForSignIn { workspace, params }: WaitForSignIn) -> Result<Value, Refused> {
        channel_of(&self.executors, &workspace)?;
        let flow = flow(&params)?;
        Ok(self.credentials.sign_in_wait(&workspace, provider(&params)?, flow, params.get("timeout_ms").and_then(Value::as_u64)).await?.to_json(flow))
    }
}
