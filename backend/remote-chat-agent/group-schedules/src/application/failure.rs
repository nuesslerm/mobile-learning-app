use super::ports::Refusal;
use agent_api_schedules::{code, message};

/// What a use case refuses with: a code of the group, or the agent group's own.
#[derive(Debug, Clone, PartialEq)]
pub struct Failure {
    pub code: String,
    pub message: String,
}

impl Failure {
    pub(crate) fn not_found(id: &str) -> Failure {
        Failure { code: code::SCHEDULE_NOT_FOUND.into(), message: message::not_found(id) }
    }

    pub(crate) fn unavailable(why: String) -> Failure {
        Failure { code: code::SCHEDULES_UNAVAILABLE.into(), message: why }
    }
}

impl From<Refusal> for Failure {
    fn from(r: Refusal) -> Failure {
        Failure { code: r.code, message: r.message }
    }
}
