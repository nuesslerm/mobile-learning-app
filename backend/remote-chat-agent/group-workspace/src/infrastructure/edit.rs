//! The `files.edit` group: reading bytes, writing, creating, stat, entry search and browse of a workspace's files, making a directory, a secret into a new file, a terminal artifact read or written under a grant of the executor, a process sample, one request to a stdio MCP server, and the two
//! diffs against a base revision, each one executor action of the workspace's executor.
use super::files::ask;
use super::respond::respond;
use crate::application::ask_files::{AskFiles, AskFilesHandler};
use agent_api_proto::{GroupName, Response};
use agent_api_workspace::edit;
use async_trait::async_trait;
use rca_agent_core::{Call, Group, Served};
use rca_exec_channel::Executors;
use std::sync::Arc;
use use_case::UseCase;

pub const EDIT_SERVED: [Served; 15] = [
    Served::service(edit::FILE_READ_CHUNK, &[exec_fs::READ_CHUNK]),
    Served::service(edit::FILE_WRITE, &[exec_fs::WRITE_FILE]),
    Served::service(edit::FILE_CREATE, &[exec_fs::CREATE_FILE]),
    Served::service(edit::FILE_STAT, &[exec_fs::STAT]),
    Served::service(edit::FILE_SEARCH, &[exec_fs::SEARCH_ENTRIES]),
    Served::service(edit::FILE_BROWSE, &[exec_fs::BROWSE]),
    Served::service(edit::FILE_MKDIR, &[exec_fs::MAKE_DIR]),
    Served::service(edit::FILE_PUT_SECRET, &[exec_fs::SECRET_FILE_PUT]),
    Served::service(edit::ARTIFACT_STAT, &[exec_fs::ARTIFACT_STAT]),
    Served::service(edit::ARTIFACT_READ, &[exec_fs::ARTIFACT_READ]),
    Served::service(edit::ARTIFACT_WRITE, &[exec_fs::ARTIFACT_WRITE]),
    Served::service(edit::PROCESS_SAMPLE, &[rca_exec_channel::PROC_SAMPLE]),
    Served::service(edit::MCP_REQUEST, &[rca_exec_channel::MCP_REQUEST]),
    Served::service(edit::TURN_DIFF, &[exec_git::GIT_DIFF]),
    Served::service(edit::THREAD_DIFF, &[exec_git::GIT_DIFF]),
];

pub struct FilesEditGroup {
    ask: UseCase<AskFiles>,
}

impl FilesEditGroup {
    pub fn new(executors: Arc<dyn Executors>) -> FilesEditGroup {
        FilesEditGroup { ask: UseCase::bind(AskFilesHandler::new(executors)) }
    }
}

#[async_trait]
impl Group for FilesEditGroup {
    fn name(&self) -> GroupName {
        edit::GROUP
    }

    fn methods(&self) -> &[Served] {
        &EDIT_SERVED
    }

    async fn handle(&self, call: Call<'_>) -> Response {
        let answer = ask(&self.ask, &EDIT_SERVED, &call).await;
        respond(call.id, answer)
    }
}
