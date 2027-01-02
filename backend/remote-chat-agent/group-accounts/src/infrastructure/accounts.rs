//! The `accounts` group: the providers and their logins, usage and credit. No reply of it carries a token: a provider is a status, a login a
//! session with the prompt its CLI printed.
use crate::application::failure::Failure;
use crate::application::ports::ProviderAccounts;
use crate::application::providers::follow_providers::{FollowProviders, FollowProvidersHandler};
use crate::application::providers::list_providers::{ListProviders, ListProvidersHandler};
use crate::application::providers::select_provider::{SelectProvider, SelectProviderHandler};
use crate::application::providers::sign_out::{SignOut, SignOutHandler};
use crate::application::providers::update_provider::{UpdateProvider, UpdateProviderHandler};
use crate::application::sign_in::answer_prompt::{AnswerPrompt, AnswerPromptHandler};
use crate::application::sign_in::cancel_sign_in::{CancelSignIn, CancelSignInHandler};
use crate::application::sign_in::follow_sign_in::{FollowSignIn, FollowSignInHandler};
use crate::application::sign_in::sessions::Sessions;
use crate::application::sign_in::start_sign_in::{StartSignIn, StartSignInHandler};
use crate::application::sign_in::wait_for_sign_in::{WaitForSignIn, WaitForSignInHandler};
use crate::application::usage::show_usage::{ShowUsage, ShowUsageHandler};
use crate::application::usage::spend_reset_credit::{SpendResetCredit, SpendResetCreditHandler};
use agent_api_accounts as api;
use agent_api_proto::{GroupName, Response};
use async_trait::async_trait;
use rca_agent_core::{Call, Group, Served};
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::Duration;
use use_case::UseCase;

pub const SERVED: [Served; 13] = [
    Served::service(api::PROVIDER_LIST, &["cli_detect"]),
    Served::service(api::PROVIDER_REFRESH, &["cli_detect"]),
    Served::service(api::PROVIDER_SELECT, &["cli_detect"]),
    Served::service(api::AUTH_START, &["login_start", "login_status", "cli_detect"]),
    Served::service(api::AUTH_RESPOND, &["login_send"]),
    Served::service(api::AUTH_COMPLETE, &[]),
    Served::service(api::AUTH_CANCEL, &["login_cancel"]),
    Served::service(api::AUTH_SUBSCRIBE, &[]),
    Served::service(api::PROVIDER_LOGOUT, &["login_cancel", "logout", "cli_detect"]),
    Served::service(api::USAGE_SUMMARY, &["cli_detect", "claude_account_request", "codex_app_server_request"]),
    Served::service(api::RESET_CREDIT, &["codex_app_server_request"]),
    Served::service(api::PROVIDER_SUBSCRIBE, &["cli_detect"]),
    Served::service(api::PROVIDER_UPDATE, &["cli_update"]),
];

pub struct AccountsGroup {
    answer_prompt: UseCase<AnswerPrompt>,
    cancel_sign_in: UseCase<CancelSignIn>,
    follow_providers: UseCase<FollowProviders>,
    follow_sign_in: UseCase<FollowSignIn>,
    list_providers: UseCase<ListProviders>,
    select_provider: UseCase<SelectProvider>,
    show_usage: UseCase<ShowUsage>,
    sign_out: UseCase<SignOut>,
    spend_reset_credit: UseCase<SpendResetCredit>,
    start_sign_in: UseCase<StartSignIn>,
    update_provider: UseCase<UpdateProvider>,
    wait_for_sign_in: UseCase<WaitForSignIn>,
}

impl AccountsGroup {
    pub fn new(sessions: Arc<Sessions>, accounts: Arc<dyn ProviderAccounts>) -> AccountsGroup {
        AccountsGroup {
            answer_prompt: UseCase::bind(AnswerPromptHandler::new(sessions.clone())),
            cancel_sign_in: UseCase::bind(CancelSignInHandler::new(sessions.clone())),
            follow_providers: UseCase::bind(FollowProvidersHandler::new(sessions.clone())),
            follow_sign_in: UseCase::bind(FollowSignInHandler::new(sessions.clone())),
            list_providers: UseCase::bind(ListProvidersHandler::new(sessions.clone())),
            select_provider: UseCase::bind(SelectProviderHandler::new(sessions.clone())),
            show_usage: UseCase::bind(ShowUsageHandler::new(sessions.clone(), accounts.clone())),
            sign_out: UseCase::bind(SignOutHandler::new(sessions.clone())),
            spend_reset_credit: UseCase::bind(SpendResetCreditHandler::new(accounts.clone())),
            start_sign_in: UseCase::bind(StartSignInHandler::new(sessions.clone())),
            update_provider: UseCase::bind(UpdateProviderHandler::new(accounts)),
            wait_for_sign_in: UseCase::bind(WaitForSignInHandler::new(sessions)),
        }
    }

    async fn list(&self, named: Option<String>) -> Result<Value, Failure> {
        Ok(api::list_result(&self.list_providers.run(ListProviders { named }).await?))
    }

    async fn answer(&self, call: &Call<'_>) -> Result<Value, Failure> {
        let params = call.params;
        Ok(match call.method {
            api::PROVIDER_LIST => self.list(None).await?,
            api::PROVIDER_REFRESH => self.list(api::optional_provider(params)?).await?,
            api::PROVIDER_SELECT => api::list_result(&self.select_provider.run(SelectProvider { provider: api::provider_param(params)? }).await?),
            api::AUTH_START => {
                let api::StartParams { provider, method } = api::StartParams::parse(params)?;
                api::auth_result(&self.start_sign_in.run(StartSignIn { provider, method }).await?)
            }
            api::AUTH_RESPOND => {
                let api::RespondParams { auth, text } = api::RespondParams::parse(params)?;
                api::auth_result(&self.answer_prompt.run(AnswerPrompt { auth, text }).await?)
            }
            api::AUTH_COMPLETE => {
                let api::CompleteParams { auth, timeout_ms } = api::CompleteParams::parse(params)?;
                api::auth_result(&self.wait_for_sign_in.run(WaitForSignIn { auth, timeout: Duration::from_millis(timeout_ms) }).await?)
            }
            api::AUTH_CANCEL => api::auth_result(&self.cancel_sign_in.run(CancelSignIn { auth: api::auth_param(params)? }).await?),
            api::AUTH_SUBSCRIBE => {
                let api::SubscribeParams { auth, after_seq } = api::SubscribeParams::parse(params)?;
                let (seq, events) = self.follow_sign_in.run(FollowSignIn { auth: auth.clone(), after_seq, sink: call.connection.sink() }).await?;
                call.connection.follow(events.topic, events.job);
                api::subscribe_result(&auth, seq)
            }
            api::PROVIDER_SUBSCRIBE => {
                api::check_no_params(params)?;
                let Ok(changes) = self.follow_providers.run(FollowProviders { sink: call.connection.sink() }).await;
                call.connection.follow(changes.topic, changes.job);
                api::providers_subscribe_result()
            }
            api::PROVIDER_LOGOUT => json!({ "provider": self.sign_out.run(SignOut { provider: api::provider_param(params)? }).await? }),
            api::USAGE_SUMMARY => {
                let Ok(rows) = self.show_usage.run(ShowUsage).await;
                api::usage_result(&rows)
            }
            api::RESET_CREDIT => {
                let api::ResetParams { provider, idempotency_key } = api::ResetParams::parse(params)?;
                let (driver, outcome) = self.spend_reset_credit.run(SpendResetCredit { provider, idempotency_key }).await?;
                api::reset_credit_result(driver.id(), outcome)
            }
            api::PROVIDER_UPDATE => {
                let (driver, updated) = self.update_provider.run(UpdateProvider { provider: api::provider_param(params)? }).await?;
                api::update_result(driver.id(), &updated)
            }
            other => unreachable!("{} is not a method of accounts", other.name()),
        })
    }
}

#[async_trait]
impl Group for AccountsGroup {
    fn name(&self) -> GroupName {
        api::GROUP
    }

    fn methods(&self) -> &[Served] {
        &SERVED
    }

    async fn handle(&self, call: Call<'_>) -> Response {
        match self.answer(&call).await {
            Ok(result) => Response::result(call.id, result),
            Err(Failure { code, message }) => Response::error(call.id, &code, message),
        }
    }
}
