//! What the groups share: their rows from the contract's, and the frame of an answer.
use crate::application::refusal::Refused;
use agent_api_hosted::Spec;
use agent_api_proto::Response;
use rca_agent_core::{Call, Served};
use serde_json::Value;

pub(crate) fn rows(specs: &[Spec]) -> Vec<Served> {
    specs.iter().map(|s| Served::service(s.method, s.actions)).collect()
}

pub(crate) fn spec_of(specs: &'static [Spec], call: &Call<'_>) -> &'static Spec {
    specs.iter().find(|s| s.method == call.method).unwrap_or_else(|| unreachable!("{} is not a method of the group", call.method.name()))
}

pub(crate) fn respond(id: Value, answer: Result<Value, Refused>) -> Response {
    match answer {
        Ok(result) => Response::result(id, result),
        Err(r) => Response::error(id, &r.code, r.message),
    }
}
