use super::hub::StateHub;
use serde_json::Value;
use std::sync::Arc;
use use_case::{Handler, Message};

/// Keeps a value and tells the followers of its scope.
pub struct WriteValue {
    pub scope: String,
    pub key: String,
    pub value: Value,
}

impl Message for WriteValue {
    type Output = ();
    type Error = String;
}

pub struct WriteValueHandler {
    hub: Arc<StateHub>,
}

impl WriteValueHandler {
    pub fn new(hub: Arc<StateHub>) -> Self {
        Self { hub }
    }
}

impl Handler<WriteValue> for WriteValueHandler {
    async fn handle(&self, message: WriteValue) -> Result<(), String> {
        self.hub.set(&message.scope, &message.key, message.value)
    }
}
