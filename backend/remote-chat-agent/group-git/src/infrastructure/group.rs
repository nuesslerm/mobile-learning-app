use crate::application::ask_git::{AskGit, AskGitHandler};
use crate::application::follow_status::{FollowStatus, FollowStatusHandler};
use crate::application::refusal::Refusal;
use agent_api_git::{self as api, SubscribeParams};
use agent_api_proto::{GroupName, Response};
use async_trait::async_trait;
use rca_agent_core::{Call, Connection, Group, Served};
use rca_exec_channel::Executors;
use serde_json::Value;
use std::sync::Arc;
use use_case::UseCase;

pub const SERVED: [Served; 24] = [
    Served::service(api::STATUS, &[exec_git::GIT_STATUS]),
    Served::service(api::REFS, &[exec_git::GIT_REFS]),
    Served::service(api::HISTORY, &[exec_git::GIT_LOG]),
    Served::service(api::DIFF, &[exec_git::GIT_DIFF]),
    Served::service(api::COMPARE, &[exec_git::GIT_COMPARE]),
    Served::service(api::STAGE, &[exec_git::GIT_STAGE]),
    Served::service(api::UNSTAGE, &[exec_git::GIT_UNSTAGE]),
    Served::service(api::DISCARD, &[exec_git::GIT_DISCARD]),
    Served::service(api::COMMIT, &[exec_git::GIT_COMMIT]),
    Served::service(api::CHECKOUT, &[exec_git::GIT_CHECKOUT]),
    Served::service(api::SWITCH_WORKTREE_BRANCH, &[exec_git::GIT_SWITCH_WORKTREE_BRANCH]),
    Served::service(api::CREATE_REF, &[exec_git::GIT_CREATE_REF]),
    Served::service(api::FETCH, &[exec_git::GIT_FETCH]),
    Served::service(api::PULL, &[exec_git::GIT_PULL]),
    Served::service(api::PUSH, &[exec_git::GIT_PUSH]),
    Served::service(api::FAST_FORWARD, &[exec_git::GIT_FAST_FORWARD]),
    Served::service(api::UPSTREAM_STATUS, &[exec_git::GIT_UPSTREAM]),
    Served::service(api::MERGE, &[exec_git::GIT_MERGE]),
    Served::service(api::REBASE, &[exec_git::GIT_REBASE]),
    Served::service(api::CONFLICT_RESOLVE, &[exec_git::GIT_CONFLICT_RESOLVE]),
    Served::service(api::BLOB, &[exec_git::GIT_BLOB]),
    Served::service(api::INIT, &[exec_git::GIT_INIT]),
    Served::service(api::IGNORED, &[exec_git::GIT_IGNORED]),
    Served::service(api::SUBSCRIBE, &[exec_git::GIT_WATCH]),
];

pub struct GitGroup {
    ask: UseCase<AskGit>,
    follow_status: UseCase<FollowStatus>,
}

impl GitGroup {
    pub fn new(executors: Arc<dyn Executors>) -> GitGroup {
        GitGroup { ask: UseCase::bind(AskGitHandler::new(executors.clone())), follow_status: UseCase::bind(FollowStatusHandler::new(executors)) }
    }

    async fn subscribe(&self, params: &Value, connection: &Connection) -> Result<Value, Refusal> {
        let params = SubscribeParams::parse(params)?;
        let (answer, status) = self.follow_status.run(FollowStatus { params, sink: connection.sink() }).await?;
        connection.follow(status.topic, status.job);
        Ok(answer)
    }
}

#[async_trait]
impl Group for GitGroup {
    fn name(&self) -> GroupName {
        api::GROUP
    }

    fn methods(&self) -> &[Served] {
        &SERVED
    }

    async fn handle(&self, call: Call<'_>) -> Response {
        let answer = match call.method {
            api::SUBSCRIBE => self.subscribe(call.params, call.connection).await,
            other => match api::spec_of(other) {
                Some(spec) => self.ask.run(AskGit { spec, params: call.params.clone() }).await,
                None => unreachable!("{} is not a method of git", other.name()),
            },
        };
        match answer {
            Ok(result) => Response::result(call.id, result),
            Err(Refusal(code, message)) => Response::error(call.id, &code, message),
        }
    }
}
