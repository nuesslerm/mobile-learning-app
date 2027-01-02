//! What the use cases ask of an executor alike: which one, the reading of its answer, and the skills it holds.
use super::ports::Refusal;
use agent_api_catalog::{code, message, SkillsResult};
use agent_api_proto::code as proto_code;
use exec_proto::Code;
use rca_exec_channel::remote::RemoteError;
use rca_exec_channel::{Executors, Route, RouteError};
use serde_json::{json, Value};

/// The executor a request names, or the only one there is.
pub(crate) fn routed(executors: &dyn Executors, named: Option<&str>) -> Result<Route, Refusal> {
    executors.route_new(named).map_err(|e| match e {
        RouteError::UnknownExecutor(name) => Refusal::new(code::UNKNOWN_EXECUTOR, message::unknown_executor(&name)),
        RouteError::AmbiguousExecutor(all) => Refusal::new(proto_code::INVALID_PARAMS, format!("several executors are attached ({}): name one", all.join(", "))),
        RouteError::NoExecutor | RouteError::UnknownWorkspace(_) => Refusal::new(Code::NoExecutor.as_str(), "no executor is attached"),
    })
}

pub(crate) fn relay(e: RemoteError) -> Refusal {
    Refusal::new(e.code(), e.message())
}

pub(crate) fn read<T: serde::de::DeserializeOwned>(result: Value) -> Result<T, Refusal> {
    serde_json::from_value(result).map_err(|e| Refusal::new(Code::InvalidArgs.as_str(), format!("the executor's answer is not the contract's: {e}")))
}

/// The skills of the workspace and of its executor's home, as the executor's `skill_scan` found them.
pub(crate) async fn scan(executors: &dyn Executors, workspace: &str, path: &str, dirs: Option<&[String]>, home_dirs: Option<&[String]>) -> Result<SkillsResult, Refusal> {
    let channel = executors.get(workspace).ok_or_else(|| Refusal::new(Code::NoExecutor.as_str(), format!("no executor is attached for workspace {workspace}")))?;
    let root = executors.place(workspace).path(path).map_err(|e| Refusal::new(Code::InvalidArgs.as_str(), e))?;
    let mut args = json!({"root": root, "home": true});
    if let Some(d) = dirs {
        args["dirs"] = json!(d);
    }
    if let Some(d) = home_dirs {
        args["home_dirs"] = json!(d);
    }
    read(channel.call(exec_fs::SKILL_SCAN, args).await.map_err(relay)?.result)
}
