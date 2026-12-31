use agent_api_proto::{code, ParamError};
use rca_exec_channel::remote::RemoteError;

/// The code and the message.
#[derive(Debug)]
pub struct Refusal(pub String, pub String);

pub(crate) fn refuse(code: &str, message: impl Into<String>) -> Refusal {
    Refusal(code.into(), message.into())
}

pub(crate) fn invalid(message: impl Into<String>) -> Refusal {
    refuse(code::INVALID_PARAMS, message)
}

impl From<ParamError> for Refusal {
    fn from(e: ParamError) -> Refusal {
        invalid(e.0)
    }
}

impl From<RemoteError> for Refusal {
    fn from(e: RemoteError) -> Refusal {
        refuse(e.code(), e.message())
    }
}
