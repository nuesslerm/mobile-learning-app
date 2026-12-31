use super::ports::{AccountError, ModelError};
use agent_api_accounts::code;
use agent_api_git::ai::code as ai_code;
use agent_api_proto::{code as proto_code, ParamError};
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

    pub(crate) fn directory(why: String) -> Failure {
        Failure::new(code::DIRECTORY_UNAVAILABLE, why)
    }
}

impl From<ParamError> for Failure {
    fn from(e: ParamError) -> Failure {
        Failure::new(proto_code::INVALID_PARAMS, e.0)
    }
}

impl From<RemoteError> for Failure {
    fn from(e: RemoteError) -> Failure {
        Failure::new(e.code(), e.message())
    }
}

impl From<AccountError> for Failure {
    fn from(e: AccountError) -> Failure {
        match e {
            AccountError::NotSupported(why) => Failure::new(code::NOT_SUPPORTED, why),
            AccountError::Unavailable(why) => Failure::new(code::ACCOUNT_UNAVAILABLE, why),
        }
    }
}

impl From<ModelError> for Failure {
    fn from((ModelError::Unavailable(why) | ModelError::NotSupported(why)): ModelError) -> Failure {
        Failure::new(ai_code::MODEL_API_UNAVAILABLE, why)
    }
}
