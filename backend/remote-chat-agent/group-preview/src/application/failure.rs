use agent_api_proto::{code, ParamError};
use rca_exec_channel::remote::RemoteError;

/// What a use case refuses with.
#[derive(Debug, Clone, PartialEq)]
pub struct Failure {
    pub code: String,
    pub message: String,
}

impl Failure {
    pub(crate) fn new(code: &str, message: impl Into<String>) -> Failure {
        Failure { code: code.into(), message: message.into() }
    }
}

impl From<ParamError> for Failure {
    fn from(e: ParamError) -> Failure {
        Failure::new(code::INVALID_PARAMS, e.0)
    }
}

impl From<RemoteError> for Failure {
    fn from(e: RemoteError) -> Failure {
        Failure::new(e.code(), e.message())
    }
}

/// How the browser of a host refuses: a code and a message.
impl From<(String, String)> for Failure {
    fn from((code, message): (String, String)) -> Failure {
        Failure { code, message }
    }
}
