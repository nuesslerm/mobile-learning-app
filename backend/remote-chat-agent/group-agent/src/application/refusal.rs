//! What the group's methods answer with: a result, or a refusal with the code and message the contract gives it.
use agent_api_agent::{code, message};
use agent_api_proto::{code as shared, ParamError};
use crate::application::ports::engine::{EngineError, Refused};

/// A request the group refuses, with the code it is answered with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    pub code: String,
    pub message: String,
}

impl Refusal {
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Refusal {
        Refusal { code: code.into(), message: message.into() }
    }

    pub(crate) fn not_found(thread: &str) -> Refusal {
        Refusal::new(code::THREAD_NOT_FOUND, message::thread_not_found(thread))
    }

    pub(crate) fn invalid(message: impl Into<String>) -> Refusal {
        Refusal::new(shared::INVALID_PARAMS, message)
    }
}

impl From<ParamError> for Refusal {
    fn from(error: ParamError) -> Refusal {
        Refusal::invalid(error.0)
    }
}

impl From<EngineError> for Refusal {
    fn from(error: EngineError) -> Refusal {
        Refusal::new(code::THREADS_UNAVAILABLE, error.0)
    }
}

impl From<Refused> for Refusal {
    fn from(refused: Refused) -> Refusal {
        Refusal { code: refused.code, message: refused.message }
    }
}
