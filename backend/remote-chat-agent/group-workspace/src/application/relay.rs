//! What the groups share: an answer that is a result or a refusal, the executor and place of a workspace, and the args of an executor action
//! for the params of a file method.
use agent_api_proto::code;
use agent_api_workspace::{edit, FileParams, FILE_DIFF, FILE_LIST, FILE_READ};
use exec_proto::Code;
use rca_exec_channel::remote::{ActionOutput, ExecutorChannel, RemoteError};
use rca_exec_channel::{Executors, Place, RouteError, WorkspaceError};
use serde::Serialize;
use serde_json::{json, Value};
use std::sync::Arc;

/// Why a method answers an error: its code and message.
#[derive(Debug, Clone, PartialEq)]
pub struct Refusal {
    pub code: String,
    pub message: String,
}

impl Refusal {
    pub(crate) fn new(code: impl Into<String>, message: impl Into<String>) -> Refusal {
        Refusal { code: code.into(), message: message.into() }
    }

    pub(crate) fn invalid(message: impl Into<String>) -> Refusal {
        Refusal::new(code::INVALID_PARAMS, message)
    }
}

impl From<agent_api_proto::ParamError> for Refusal {
    fn from(e: agent_api_proto::ParamError) -> Refusal {
        Refusal::invalid(e.0)
    }
}

impl From<RemoteError> for Refusal {
    fn from(e: RemoteError) -> Refusal {
        Refusal::new(e.code(), e.message())
    }
}

impl From<RouteError> for Refusal {
    fn from(e: RouteError) -> Refusal {
        match e {
            RouteError::NoExecutor => Refusal::new(Code::NoExecutor.as_str(), "no executor is attached"),
            RouteError::UnknownExecutor(id) => Refusal::new(Code::NoExecutor.as_str(), format!("no executor {id} is attached")),
            RouteError::AmbiguousExecutor(ids) => Refusal::new(agent_api_workspace::code::AMBIGUOUS_EXECUTOR, format!("several executors are attached, name one of: {}", ids.join(", "))),
            RouteError::UnknownWorkspace(w) => Refusal::new(agent_api_workspace::code::UNKNOWN_WORKSPACE, format!("no workspace {w}")),
        }
    }
}

pub(crate) fn value(result: &impl Serialize) -> Result<Value, Refusal> {
    serde_json::to_value(result).map_err(|e| Refusal::new("INTERNAL", e.to_string()))
}

/// The channel of the executor that owns `workspace`, and where the workspace lies at it.
pub(crate) struct Target {
    pub channel: Arc<dyn ExecutorChannel>,
    pub place: Place,
}

impl Target {
    pub(crate) async fn call(&self, action: &str, args: Value) -> Result<ActionOutput, Refusal> {
        Ok(self.channel.call(action, args).await?)
    }
}

pub(crate) fn target(executors: &dyn Executors, workspace: &str) -> Result<Target, Refusal> {
    match executors.get(workspace) {
        Some(channel) => Ok(Target { channel, place: executors.place(workspace) }),
        None => Err(Refusal::new(Code::NoExecutor.as_str(), format!("no executor is attached for workspace {workspace}"))),
    }
}

/// The args of the executor action for a file method: its params, with the path moved under the workspace's place, a search scoped to it,
/// and a diff aimed at its worktree.
pub(crate) fn executor_args(method: agent_api_proto::Method, mut params: FileParams, place: &Place) -> Result<Value, Refusal> {
    let place_path = |path: &str| place.path(path).map_err(Refusal::invalid);
    match method {
        FILE_DIFF | edit::TURN_DIFF | edit::THREAD_DIFF => {
            if let Some(worktree) = &place.worktree {
                let mut args = params.executor_args();
                args["worktree"] = json!(worktree);
                return Ok(args);
            }
            params.path = match (params.path.take(), &place.prefix) {
                (Some(path), _) => Some(place_path(&path)?),
                (None, prefix) => prefix.clone(),
            };
            Ok(params.executor_args())
        }
        edit::FILE_SEARCH => {
            params.path = place.search_path(params.path.as_deref()).map_err(Refusal::invalid)?;
            Ok(params.executor_args())
        }
        edit::FILE_BROWSE | edit::ARTIFACT_STAT | edit::ARTIFACT_READ | edit::ARTIFACT_WRITE => {
            // An absolute path is the executor's to allow or refuse; a relative one is the workspace's
            if let Some(path) = params.path.clone().filter(|p| !std::path::Path::new(p).is_absolute()) {
                params.path = Some(place_path(&path)?);
            }
            let mut args = params.executor_args();
            // Below a prefix the executor serves the workspace and its allowed artifact directories, not the rest of its root
            if method != edit::FILE_BROWSE {
                if let Some(prefix) = &place.prefix {
                    args["within"] = json!(prefix);
                }
            }
            Ok(args)
        }
        FILE_READ | FILE_LIST | edit::FILE_READ_CHUNK | edit::FILE_WRITE | edit::FILE_CREATE | edit::FILE_STAT | edit::FILE_MKDIR | edit::FILE_PUT_SECRET => {
            params.path = params.path.take().map(|p| place_path(&p)).transpose()?;
            Ok(params.executor_args())
        }
        edit::PROCESS_SAMPLE => Ok(params.executor_args()),
        edit::MCP_REQUEST => {
            // The executor reads `.mcp.json` at its own root, so a workspace below it or a worktree would be answered with the wrong servers
            if place.prefix.is_some() || place.worktree.is_some() {
                return Err(Refusal::invalid("mcp.request runs in an executor's root workspace only"));
            }
            Ok(params.executor_args())
        }
        other => unreachable!("{} is no file method", other.name()),
    }
}

/// The refusal of an executor registry that would not take a workspace.
pub(crate) fn not_added(e: WorkspaceError) -> Refusal {
    match e {
        WorkspaceError::Taken { workspace, .. } => taken(&workspace),
        WorkspaceError::UnknownExecutor(id) => Refusal::new(Code::NoExecutor.as_str(), format!("no executor {id} is attached")),
    }
}

pub(crate) fn taken(workspace: &str) -> Refusal {
    Refusal::new(agent_api_workspace::code::WORKSPACE_EXISTS, format!("workspace {workspace} exists"))
}

/// The worktree's name when `workspace` is one, else the refusal that says it is not (or not known).
pub(crate) fn worktree_of(executors: &dyn Executors, workspace: &str) -> Result<String, Refusal> {
    if executors.owner(workspace).is_none() {
        return Err(Refusal::new(agent_api_workspace::code::UNKNOWN_WORKSPACE, format!("no workspace {workspace}")));
    }
    executors.place(workspace).worktree.ok_or_else(|| Refusal::new(agent_api_workspace::code::NOT_A_WORKTREE, format!("{workspace} is not a worktree")))
}
