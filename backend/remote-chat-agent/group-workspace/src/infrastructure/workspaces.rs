//! The `workspace` group: `workspace.list`, `workspace.create`, `workspace.remove` and `repo.list`. A workspace is the root of an executor or a directory
//! below it (a new one is always a directory: the root is a workspace already); creating one only records it for the executor that will serve it (the directory is not looked at here: a file method that names
//! a directory that is not there is answered by the executor with `NOT_FOUND`). `workspace.activate` and `repo.hooks` of the
//! owner set are not served, so `service.status` does not list the group.
use super::respond::respond;
use crate::application::create_workspace::{CreateWorkspace, CreateWorkspaceHandler};
use crate::application::list_repos::{ListRepos, ListReposHandler};
use crate::application::list_workspaces::{ListWorkspaces, ListWorkspacesHandler};
use crate::application::remove_workspace::{RemoveWorkspace, RemoveWorkspaceHandler};
use crate::application::relay::{value, Refusal};
use agent_api_proto::{GroupName, Response};
use agent_api_workspace::{self as workspace, CreateParams};
use async_trait::async_trait;
use rca_agent_core::{Call, Group, Served};
use rca_exec_channel::Executors;
use serde_json::Value;
use std::sync::Arc;
use use_case::UseCase;

pub const WORKSPACE_SERVED: [Served; 4] = [Served::service(workspace::LIST, &[]), Served::service(workspace::WORKSPACE_CREATE, &[]), Served::service(workspace::WORKSPACE_REMOVE, &[]), Served::service(workspace::REPO_LIST, &[])];

/// The methods of the owner set this service does not answer yet (`docs/plans/rca-parity/plan.md`, section 2).
pub const WORKSPACE_PENDING: [&str; 2] = ["workspace.activate", "repo.hooks"];

pub struct WorkspaceGroup {
    create_workspace: UseCase<CreateWorkspace>,
    list_repos: UseCase<ListRepos>,
    list_workspaces: UseCase<ListWorkspaces>,
    remove_workspace: UseCase<RemoveWorkspace>,
}

impl WorkspaceGroup {
    pub fn new(executors: Arc<dyn Executors>) -> WorkspaceGroup {
        WorkspaceGroup {
            create_workspace: UseCase::bind(CreateWorkspaceHandler::new(executors.clone())),
            list_repos: UseCase::bind(ListReposHandler::new(executors.clone())),
            list_workspaces: UseCase::bind(ListWorkspacesHandler::new(executors.clone())),
            remove_workspace: UseCase::bind(RemoveWorkspaceHandler::new(executors)),
        }
    }

    async fn answer(&self, call: &Call<'_>) -> Result<Value, Refusal> {
        match call.method {
            workspace::LIST => {
                let Ok(listed) = self.list_workspaces.run(ListWorkspaces).await;
                Ok(listed.to_value())
            }
            workspace::WORKSPACE_CREATE => value(&self.create_workspace.run(CreateWorkspace(CreateParams::parse(call.params)?)).await?),
            workspace::WORKSPACE_REMOVE => value(&self.remove_workspace.run(RemoveWorkspace { workspace: workspace::workspace_param(call.params)? }).await?),
            workspace::REPO_LIST => {
                let Ok(repos) = self.list_repos.run(ListRepos).await;
                value(&repos)
            }
            other => unreachable!("{} is not a method of the workspace group", other.name()),
        }
    }
}

#[async_trait]
impl Group for WorkspaceGroup {
    fn name(&self) -> GroupName {
        workspace::WORKSPACE
    }

    fn methods(&self) -> &[Served] {
        &WORKSPACE_SERVED
    }

    fn pending(&self) -> &[&'static str] {
        &WORKSPACE_PENDING
    }

    async fn handle(&self, call: Call<'_>) -> Response {
        let answer = self.answer(&call).await;
        respond(call.id, answer)
    }
}
