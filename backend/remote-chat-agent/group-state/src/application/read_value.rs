use super::hub::StateHub;
use serde_json::Value;
use std::convert::Infallible;
use std::sync::Arc;
use use_case::{Handler, Message};

/// Reads the value a scope keeps under a key.
pub struct ReadValue {
    pub scope: String,
    pub key: String,
}

impl Message for ReadValue {
    type Output = Option<Value>;
    type Error = Infallible;
}

pub struct ReadValueHandler {
    hub: Arc<StateHub>,
}

impl ReadValueHandler {
    pub fn new(hub: Arc<StateHub>) -> Self {
        Self { hub }
    }
}

impl Handler<ReadValue> for ReadValueHandler {
    async fn handle(&self, message: ReadValue) -> Result<Option<Value>, Infallible> {
        Ok(self.hub.get(&message.scope, &message.key))
    }
}
