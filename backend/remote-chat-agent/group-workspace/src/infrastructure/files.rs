//! The `files` group: `file.read`, `file.list` and `file.diff`, each performed by the executor of the workspace the params name. The result
//! is the executor's, relayed unchanged, and so is its failure, with its own code.
use super::respond::respond;
use crate::application::ask_files::{AskFiles, AskFilesHandler};
use crate::application::relay::Refusal;
use agent_api_proto::{GroupName, Response};
use agent_api_workspace::{self as workspace, FileParams};
use async_trait::async_trait;
use rca_agent_core::{Call, Group, Served};
use rca_exec_channel::Executors;
use serde_json::Value;
use std::sync::Arc;
use use_case::UseCase;

pub const FILES_SERVED: [Served; 3] = [
    Served::service(workspace::FILE_READ, &[exec_fs::READ_FILE]),
    Served::service(workspace::FILE_LIST, &[exec_fs::LIST_DIR]),
    Served::service(workspace::FILE_DIFF, &[exec_git::GIT_DIFF]),
];

pub struct FilesGroup {
    ask: UseCase<AskFiles>,
}

impl FilesGroup {
    pub fn new(executors: Arc<dyn Executors>) -> FilesGroup {
        FilesGroup { ask: UseCase::bind(AskFilesHandler::new(executors)) }
    }
}

/// Runs one file method; shared by the two groups of them.
pub(crate) async fn ask(files: &UseCase<AskFiles>, served: &[Served], call: &Call<'_>) -> Result<Value, Refusal> {
    let [action] = served.iter().find(|s| s.method == call.method).map(|s| s.actions).unwrap_or_default() else {
        unreachable!("a file method calls exactly one executor action (the group's rows)")
    };
    files.run(AskFiles { method: call.method, action, params: FileParams::parse(call.method, call.params)? }).await
}

#[async_trait]
impl Group for FilesGroup {
    fn name(&self) -> GroupName {
        workspace::FILES
    }

    fn methods(&self) -> &[Served] {
        &FILES_SERVED
    }

    async fn handle(&self, call: Call<'_>) -> Response {
        let answer = ask(&self.ask, &FILES_SERVED, &call).await;
        respond(call.id, answer)
    }
}
