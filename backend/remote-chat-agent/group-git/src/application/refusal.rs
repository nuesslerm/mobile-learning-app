//! What the use cases share: a refusal, and the executor of a workspace with the args aimed at it.
use agent_api_proto::code;
use exec_proto::Code;
use rca_exec_channel::remote::{ExecutorChannel, RemoteError};
use rca_exec_channel::Executors;
use serde_json::{json, Value};
use std::sync::Arc;

/// The code and the message.
#[derive(Debug)]
pub struct Refusal(pub String, pub String);

pub(crate) fn refuse(code: &str, message: impl Into<String>) -> Refusal {
    Refusal(code.into(), message.into())
}

impl From<agent_api_proto::ParamError> for Refusal {
    fn from(e: agent_api_proto::ParamError) -> Refusal {
        refuse(code::INVALID_PARAMS, e.0)
    }
}

impl From<RemoteError> for Refusal {
    fn from(e: RemoteError) -> Refusal {
        refuse(e.code(), e.message())
    }
}

/// The channel of the workspace's executor and the args of `action`, aimed at the worktree when the workspace is one.
pub(crate) fn aimed(executors: &dyn Executors, workspace: &str, mut args: Value) -> Result<(Arc<dyn ExecutorChannel>, Value), Refusal> {
    let channel = executors.get(workspace).ok_or_else(|| refuse(Code::NoExecutor.as_str(), format!("no executor is attached for workspace {workspace}")))?;
    let place = executors.place(workspace);
    match place.worktree {
        Some(worktree) => args["worktree"] = json!(worktree),
        None if place.prefix.is_some() => return Err(refuse(Code::InvalidArgs.as_str(), format!("git is not served for workspace {workspace}: it is a directory inside the repository, and git acts on the repository root"))),
        None => {}
    }
    Ok((channel, args))
}
