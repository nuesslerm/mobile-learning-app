use super::rows::{respond, rows};
use crate::application::clones::{CancelClone, CancelCloneHandler, Clones, FollowClones, FollowClonesHandler, ShowClone, ShowCloneHandler, StartClone, StartCloneHandler};
use crate::application::refusal::Refused;
use agent_api_hosted::clone::{self, CloneRef, SubscribeParams};
use agent_api_hosted as api;
use agent_api_proto::{GroupName, Response};
use async_trait::async_trait;
use rca_agent_core::{Call, Connection, Group, Served};
use rca_exec_channel::Executors;
use serde_json::Value;
use std::sync::Arc;
use use_case::UseCase;

/// `hosted.clone`: `clone.start` answers at once with the clone's id and the executor's clone runs on; the other methods answer from the log.
pub struct HostedCloneGroup {
    cancel: UseCase<CancelClone>,
    follow: UseCase<FollowClones>,
    show: UseCase<ShowClone>,
    start: UseCase<StartClone>,
    served: Vec<Served>,
}

impl HostedCloneGroup {
    pub fn new(executors: Arc<dyn Executors>) -> HostedCloneGroup {
        let clones = Arc::new(Clones::default());
        HostedCloneGroup {
            cancel: UseCase::bind(CancelCloneHandler::new(clones.clone())),
            follow: UseCase::bind(FollowClonesHandler::new(clones.clone())),
            show: UseCase::bind(ShowCloneHandler::new(clones.clone())),
            start: UseCase::bind(StartCloneHandler::new(executors, clones)),
            served: rows(clone::SPECS),
        }
    }

    async fn subscribe(&self, params: &Value, connection: &Connection) -> Result<Value, Refused> {
        let params = SubscribeParams::parse(params)?;
        let (answer, clones) = self.follow.run(FollowClones { params, sink: connection.sink() }).await?;
        connection.follow(clones.topic, clones.job);
        Ok(answer)
    }

    async fn answer(&self, call: &Call<'_>) -> Result<Value, Refused> {
        match call.method {
            clone::START => self.start.run(StartClone { workspace: api::workspace_param(call.params)?, params: call.params.clone() }).await,
            clone::STATUS => self.show.run(ShowClone(CloneRef::parse(call.params)?)).await,
            clone::CANCEL => self.cancel.run(CancelClone(CloneRef::parse(call.params)?)).await,
            clone::SUBSCRIBE => self.subscribe(call.params, call.connection).await,
            other => unreachable!("{} is not a method of hosted.clone", other.name()),
        }
    }
}

#[async_trait]
impl Group for HostedCloneGroup {
    fn name(&self) -> GroupName {
        api::GROUP_CLONE
    }

    fn methods(&self) -> &[Served] {
        &self.served
    }

    async fn handle(&self, call: Call<'_>) -> Response {
        let answer = self.answer(&call).await;
        respond(call.id, answer)
    }
}
