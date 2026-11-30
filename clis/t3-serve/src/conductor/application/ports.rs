use agent_api_proto::Method;
use serde_json::Value;

pub trait Agent {
    fn call(&mut self, method: Method, params: Value) -> Result<Value, String>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Write {
    Workspace,
    Chat,
    Turn,
}

#[derive(Debug, PartialEq)]
pub enum Claim {
    Acquired,
    Pending,
    Completed(Value),
    Conflict,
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
}
