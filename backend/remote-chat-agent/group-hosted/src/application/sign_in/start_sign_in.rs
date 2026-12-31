use super::provider;
use crate::application::ports::HostCredentials;
use crate::application::refusal::{channel_of, Refused};
use agent_api_proto::text;
use rca_exec_channel::Executors;
use serde_json::Value;
use std::sync::Arc;
use use_case::{Handler, Message};

/// Starts a sign-in at the machine and answers with the code and the address the person opens.
pub struct StartSignIn {
    pub workspace: String,
    pub params: Value,
}

impl Message for StartSignIn {
    type Output = Value;
    type Error = Refused;
}

pub struct StartSignInHandler {
    executors: Arc<dyn Executors>,
    credentials: Arc<dyn HostCredentials>,
}

impl StartSignInHandler {
    pub fn new(executors: Arc<dyn Executors>, credentials: Arc<dyn HostCredentials>) -> Self {
        Self { executors, credentials }
    }
}

impl Handler<StartSignIn> for StartSignInHandler {
    async fn handle(&self, StartSignIn { workspace, params }: StartSignIn) -> Result<Value, Refused> {
        channel_of(&self.executors, &workspace)?;
        Ok(self.credentials.sign_in_start(&workspace, provider(&params)?, text(&params, "host")).await?.to_json())
    }
}
