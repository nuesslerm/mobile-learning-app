use agent_api_proto::Method;
use serde_json::Value;
use std::collections::HashMap;

pub trait Agent {
    fn call(&mut self, method: Method, params: Value) -> Result<Value, String>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Write {
    Workspace,
    Chat,
    Turn,
    Rollback,
    Cancel,
    Steer,
    ApprovalReply,
}

#[derive(Debug, PartialEq)]
pub enum Claim {
    Acquired,
    Pending,
    Completed(Value),
    Conflict,
}

pub struct HistoryIdentity {
    pub turn: String,
    pub user_message: String,
    pub provider_config: Option<Value>,
}

pub struct ApprovalTarget {
    pub thread: String,
    pub approval: String,
    pub pending: bool,
}

pub trait State {
    /// Atomically stores the request on first delivery and compares it on every repeat.
    fn claim(&mut self, kind: Write, id: &str, request: &Value) -> Result<Claim, String>;
    fn complete(
        &mut self,
        kind: Write,
        id: &str,
        result: &Value,
        context: &Value,
    ) -> Result<(), String>;
    fn result(&self, kind: Write, id: &str) -> Result<Option<Value>, String>;
    fn approval_target(&self, id: i64) -> Result<Option<ApprovalTarget>, String>;
    fn active_turn(&self, chat: &str, thread: &str) -> Result<Option<String>, String>;
    fn history_identities(&self, chat: &str) -> Result<HashMap<String, HistoryIdentity>, String>;
}
