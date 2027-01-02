//! Why a request over the socket is not answered.
use crate::application::ports::AgentError;
use serde_json::{Value, json};

/// Why a query did not answer: a payload the decoder refuses (a defect on the wire) or the error the RPC declares.
#[derive(Debug, PartialEq)]
pub enum QueryFailure {
    Defect(String),
    Error(Value),
}

pub(crate) fn field<'a>(payload: &'a Value, key: &str) -> Result<&'a str, QueryFailure> {
    payload.get(key).and_then(Value::as_str).filter(|s| !s.is_empty()).ok_or_else(|| QueryFailure::Defect(format!("Missing key\n  at [\"{key}\"]")))
}

/// The error an RPC declares as `tag`, with the agent API's refusal as its message and `extra`'s fields beside it.
pub(crate) fn failed_with(tag: &str, e: &AgentError, extra: Value) -> QueryFailure {
    let mut error = json!({"_tag": tag, "message": e.message()});
    if let (Some(into), Some(from)) = (error.as_object_mut(), extra.as_object()) {
        into.extend(from.clone());
    }
    QueryFailure::Error(error)
}
