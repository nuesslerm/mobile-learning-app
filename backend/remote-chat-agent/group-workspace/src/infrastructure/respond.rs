use crate::application::relay::Refusal;
use agent_api_proto::Response;
use serde_json::Value;

pub(crate) fn respond(id: Value, answer: Result<Value, Refusal>) -> Response {
    match answer {
        Ok(result) => Response::result(id, result),
        Err(refusal) => Response::error(id, &refusal.code, refusal.message),
    }
}
