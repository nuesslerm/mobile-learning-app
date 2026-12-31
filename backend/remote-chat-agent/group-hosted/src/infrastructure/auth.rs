use super::rows::{respond, rows, spec_of};
use crate::application::ask_provider::{AskProvider, AskProviderHandler};
use crate::application::ports::HostCredentials;
use crate::application::refusal::Refused;
use crate::application::sign_in::{CancelSignIn, CancelSignInHandler, CheckAccess, CheckAccessHandler, DiscoverProviders, DiscoverProvidersHandler, StartSignIn, StartSignInHandler, WaitForSignIn, WaitForSignInHandler};
use agent_api_hosted::{self as api, auth, Spec};
use agent_api_proto::{GroupName, Response};
use async_trait::async_trait;
use rca_agent_core::{Call, Group, Served};
use rca_exec_channel::Executors;
use serde_json::Value;
use std::sync::Arc;
use use_case::UseCase;

pub const SERVED_AUTH: &[Spec] = auth::SPECS;

/// `hosted.auth`: the sign-in methods go through the `HostCredentials` port, the repository ones to the executor's actions.
pub struct HostedAuthGroup {
    ask: UseCase<AskProvider>,
    cancel_sign_in: UseCase<CancelSignIn>,
    check_access: UseCase<CheckAccess>,
    discover: UseCase<DiscoverProviders>,
    start_sign_in: UseCase<StartSignIn>,
    wait_for_sign_in: UseCase<WaitForSignIn>,
    served: Vec<Served>,
}

impl HostedAuthGroup {
    pub fn new(executors: Arc<dyn Executors>, credentials: Arc<dyn HostCredentials>) -> HostedAuthGroup {
        HostedAuthGroup {
            ask: UseCase::bind(AskProviderHandler::new(executors.clone())),
            cancel_sign_in: UseCase::bind(CancelSignInHandler::new(executors.clone(), credentials.clone())),
            check_access: UseCase::bind(CheckAccessHandler::new(executors.clone(), credentials.clone())),
            discover: UseCase::bind(DiscoverProvidersHandler::new(executors.clone(), credentials.clone())),
            start_sign_in: UseCase::bind(StartSignInHandler::new(executors.clone(), credentials.clone())),
            wait_for_sign_in: UseCase::bind(WaitForSignInHandler::new(executors, credentials)),
            served: rows(auth::SPECS),
        }
    }

    async fn answer(&self, spec: &'static Spec, params: Value) -> Result<Value, Refused> {
        let workspace = api::workspace_param(&params)?;
        match spec.method {
            auth::DISCOVER => self.discover.run(DiscoverProviders { workspace, params }).await,
            auth::APP_ACCESS => self.check_access.run(CheckAccess { workspace, params }).await,
            auth::SIGN_IN_START => self.start_sign_in.run(StartSignIn { workspace, params }).await,
            auth::SIGN_IN_WAIT => self.wait_for_sign_in.run(WaitForSignIn { workspace, params }).await,
            auth::SIGN_IN_CANCEL => self.cancel_sign_in.run(CancelSignIn { workspace, params }).await,
            _ => self.ask.run(AskProvider { spec, params }).await,
        }
    }
}

#[async_trait]
impl Group for HostedAuthGroup {
    fn name(&self) -> GroupName {
        api::GROUP_AUTH
    }

    fn methods(&self) -> &[Served] {
        &self.served
    }

    async fn handle(&self, call: Call<'_>) -> Response {
        let answer = self.answer(spec_of(auth::SPECS, &call), call.params.clone()).await;
        respond(call.id, answer)
    }
}
