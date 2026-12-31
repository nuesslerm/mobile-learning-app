use super::{flow, provider};
use crate::application::ports::HostCredentials;
use crate::application::refusal::{channel_of, Refused};
use rca_exec_channel::Executors;
use serde_json::{json, Value};
use std::sync::Arc;
use use_case::{Handler, Message};

/// Stops a sign-in in progress.
pub struct CancelSignIn {
    pub workspace: String,
    pub params: Value,
}

impl Message for CancelSignIn {
    type Output = Value;
    type Error = Refused;
}

pub struct CancelSignInHandler {
    executors: Arc<dyn Executors>,
    credentials: Arc<dyn HostCredentials>,
}

impl CancelSignInHandler {
    pub fn new(executors: Arc<dyn Executors>, credentials: Arc<dyn HostCredentials>) -> Self {
        Self { executors, credentials }
    }
}

impl Handler<CancelSignIn> for CancelSignInHandler {
    async fn handle(&self, CancelSignIn { workspace, params }: CancelSignIn) -> Result<Value, Refused> {
        channel_of(&self.executors, &workspace)?;
        let flow = flow(&params)?;
        let cancelled = self.credentials.sign_in_cancel(&workspace, provider(&params)?, flow).await?;
        Ok(json!({"flow": flow, "cancelled": cancelled}))
    }
}
