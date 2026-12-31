//! How a group answers: a result, or a refusal, as the response frame of the request.
use agent_api_agent::code;
use agent_api_proto::Response;
use crate::application::refusal::Refusal;
use serde_json::Value;

pub type Answer = Result<Value, Refusal>;

pub fn to_value<T: serde::Serialize>(result: &T) -> Answer {
    serde_json::to_value(result).map_err(|e| Refusal::new(code::THREADS_UNAVAILABLE, e.to_string()))
}

/// The response frame of `answer` to the request `id`.
pub fn respond(id: Value, answer: Answer) -> Response {
    match answer {
        Ok(result) => Response::result(id, result),
        Err(refusal) => Response::error(id, &refusal.code, refusal.message),
    }
}
