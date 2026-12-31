use super::hub::StateHub;
use serde_json::Value;
use std::sync::Arc;
use use_case::{Handler, Message};

/// Keeps `next` only when the value is still the `expected` one; otherwise answers with what is there.
pub struct SwapValue {
    pub scope: String,
    pub key: String,
    pub expected: Value,
    pub next: Value,
}

impl Message for SwapValue {
    type Output = Value;
    type Error = String;
}

pub struct SwapValueHandler {
    hub: Arc<StateHub>,
}

impl SwapValueHandler {
    pub fn new(hub: Arc<StateHub>) -> Self {
        Self { hub }
    }
}

impl Handler<SwapValue> for SwapValueHandler {
    async fn handle(&self, message: SwapValue) -> Result<Value, String> {
        self.hub.compare_and_set(&message.scope, &message.key, &message.expected, message.next)
    }
}
