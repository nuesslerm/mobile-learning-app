//! The `workspace.worktrees` group: `worktree.create`, `remove` and `list` over the executor's worktree actions, and the progress of a
//! worktree's setup commands (`worktree.setup.subscribe`, `worktree.setup.cancel`). A worktree is a workspace of its own once created, owned
//! by the executor that made it and lying at the path that executor named. Every method of the group is served, so `service.status` lists it.
use super::respond::respond;
use crate::application::cancel_setup::{CancelSetup, CancelSetupHandler};
use crate::application::create_worktree::{CreateWorktree, CreateWorktreeHandler};
use crate::application::follow_setup::{FollowSetup, FollowSetupHandler};
use crate::application::list_worktrees::{ListWorktrees, ListWorktreesHandler};
use crate::application::remove_worktree::{RemoveWorktree, RemoveWorktreeHandler};
use crate::application::relay::{value, Refusal};
use crate::application::setup::Runs;
use agent_api_proto::{GroupName, Response};
use agent_api_workspace::workspace_param;
use agent_api_workspace::worktrees::{self as wt, CreateParams, RemoveParams, SubscribeParams};
use async_trait::async_trait;
use rca_agent_core::{Call, Connection, Group, Served};
use rca_exec_channel::Executors;
use serde_json::Value;
use std::sync::Arc;
use use_case::UseCase;

pub const WORKTREES_SERVED: [Served; 5] = [
    Served::service(wt::WORKTREE_CREATE, &[exec_git::GIT_WORKTREE_ADD, exec_git::WORKTREE_SETUP]),
    Served::service(wt::WORKTREE_REMOVE, &[exec_git::GIT_WORKTREE_REMOVE]),
    Served::service(wt::WORKTREE_LIST, &[exec_git::GIT_WORKTREE_LIST]),
    Served::service(wt::SETUP_SUBSCRIBE, &[]),
    Served::service(wt::SETUP_CANCEL, &[]),
];

/// The group serves every method it names: `scratch.ensure`, `repo.refs` and `repo.sparse.*` moved to later sub-groups (plan, section 2).
pub const WORKTREES_PENDING: [&str; 0] = [];

pub struct WorktreesGroup {
    cancel_setup: UseCase<CancelSetup>,
    create_worktree: UseCase<CreateWorktree>,
    follow_setup: UseCase<FollowSetup>,
    list_worktrees: UseCase<ListWorktrees>,
    remove_worktree: UseCase<RemoveWorktree>,
}

impl WorktreesGroup {
    pub fn new(executors: Arc<dyn Executors>) -> WorktreesGroup {
        let runs = Arc::new(Runs::default());
        WorktreesGroup {
            cancel_setup: UseCase::bind(CancelSetupHandler::new(executors.clone(), runs.clone())),
            create_worktree: UseCase::bind(CreateWorktreeHandler::new(executors.clone(), runs.clone())),
            follow_setup: UseCase::bind(FollowSetupHandler::new(executors.clone(), runs.clone())),
            list_worktrees: UseCase::bind(ListWorktreesHandler::new(executors.clone())),
            remove_worktree: UseCase::bind(RemoveWorktreeHandler::new(executors, runs)),
        }
    }

    async fn subscribe(&self, params: &Value, connection: &Connection) -> Result<Value, Refusal> {
        let params = SubscribeParams::parse(params)?;
        let (answer, setup) = self.follow_setup.run(FollowSetup { params, sink: connection.sink() }).await?;
        connection.follow(setup.topic, setup.job);
        value(&answer)
    }

    async fn answer(&self, call: &Call<'_>) -> Result<Value, Refusal> {
        match call.method {
            wt::WORKTREE_CREATE => self.create_worktree.run(CreateWorktree(CreateParams::parse(call.params)?)).await,
            wt::WORKTREE_REMOVE => value(&self.remove_worktree.run(RemoveWorktree(RemoveParams::parse(call.params)?)).await?),
            wt::WORKTREE_LIST => self.list_worktrees.run(ListWorktrees { workspace: workspace_param(call.params)? }).await,
            wt::SETUP_SUBSCRIBE => self.subscribe(call.params, call.connection).await,
            wt::SETUP_CANCEL => value(&self.cancel_setup.run(CancelSetup { workspace: workspace_param(call.params)? }).await?),
            other => unreachable!("{} is not a method of workspace.worktrees", other.name()),
        }
    }
}

#[async_trait]
impl Group for WorktreesGroup {
    fn name(&self) -> GroupName {
        wt::GROUP
    }

    fn methods(&self) -> &[Served] {
        &WORKTREES_SERVED
    }

    fn pending(&self) -> &[&'static str] {
        &WORKTREES_PENDING
    }

    async fn handle(&self, call: Call<'_>) -> Response {
        let answer = self.answer(&call).await;
        respond(call.id, answer)
    }
}
