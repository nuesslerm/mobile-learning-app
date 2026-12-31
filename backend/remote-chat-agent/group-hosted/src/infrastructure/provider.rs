//! The groups whose every method is one action of the provider's CLI, asked of the workspace's executor or, with no workspace, of one signed in.
use super::rows::{respond, rows, spec_of};
use crate::application::ask_provider::{AskProvider, AskProviderHandler};
use agent_api_hosted as api;
use agent_api_proto::{GroupName, Response};
use async_trait::async_trait;
use rca_agent_core::{Call, Group, Served};
use rca_exec_channel::Executors;
use std::sync::Arc;
use use_case::UseCase;

/// `hosted.pr`: every method is one executor action; the result and the refusal are the executor's.
pub struct HostedPrGroup {
    ask: UseCase<AskProvider>,
    served: Vec<Served>,
}

impl HostedPrGroup {
    pub fn new(executors: Arc<dyn Executors>) -> HostedPrGroup {
        HostedPrGroup { ask: UseCase::bind(AskProviderHandler::new(executors)), served: rows(api::pr::SPECS) }
    }
}

#[async_trait]
impl Group for HostedPrGroup {
    fn name(&self) -> GroupName {
        api::GROUP_PR
    }

    fn methods(&self) -> &[Served] {
        &self.served
    }

    async fn handle(&self, call: Call<'_>) -> Response {
        let spec = spec_of(api::pr::SPECS, &call);
        respond(call.id, self.ask.run(AskProvider { spec, params: call.params.clone() }).await)
    }
}

/// `hosted.issue`: every method is one executor action; the result and the refusal are the executor's.
pub struct HostedIssueGroup {
    ask: UseCase<AskProvider>,
    served: Vec<Served>,
}

impl HostedIssueGroup {
    pub fn new(executors: Arc<dyn Executors>) -> HostedIssueGroup {
        HostedIssueGroup { ask: UseCase::bind(AskProviderHandler::new(executors)), served: rows(api::issue::SPECS) }
    }
}

#[async_trait]
impl Group for HostedIssueGroup {
    fn name(&self) -> GroupName {
        api::GROUP_ISSUE
    }

    fn methods(&self) -> &[Served] {
        &self.served
    }

    async fn handle(&self, call: Call<'_>) -> Response {
        let spec = spec_of(api::issue::SPECS, &call);
        respond(call.id, self.ask.run(AskProvider { spec, params: call.params.clone() }).await)
    }
}

/// `hosted.project`: every method is one executor action; the result and the refusal are the executor's.
pub struct HostedProjectGroup {
    ask: UseCase<AskProvider>,
    served: Vec<Served>,
}

impl HostedProjectGroup {
    pub fn new(executors: Arc<dyn Executors>) -> HostedProjectGroup {
        HostedProjectGroup { ask: UseCase::bind(AskProviderHandler::new(executors)), served: rows(api::project::SPECS) }
    }
}

#[async_trait]
impl Group for HostedProjectGroup {
    fn name(&self) -> GroupName {
        api::GROUP_PROJECT
    }

    fn methods(&self) -> &[Served] {
        &self.served
    }

    async fn handle(&self, call: Call<'_>) -> Response {
        let spec = spec_of(api::project::SPECS, &call);
        respond(call.id, self.ask.run(AskProvider { spec, params: call.params.clone() }).await)
    }
}
