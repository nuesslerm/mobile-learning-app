use super::provider;
use crate::application::ask_provider::relay;
use crate::application::ports::HostCredentials;
use crate::application::refusal::{channel_of, Refused};
use agent_api_hosted::auth;
use agent_api_proto::text;
use rca_exec_channel::Executors;
use serde_json::{json, Value};
use std::sync::Arc;
use use_case::{Handler, Message};

/// The signed-in account's permission on the repository; none when the machine is signed out or the repository is not visible to it.
pub struct CheckAccess {
    pub workspace: String,
    pub params: Value,
}

impl Message for CheckAccess {
    type Output = Value;
    type Error = Refused;
}

pub struct CheckAccessHandler {
    executors: Arc<dyn Executors>,
    credentials: Arc<dyn HostCredentials>,
}

impl CheckAccessHandler {
    pub fn new(executors: Arc<dyn Executors>, credentials: Arc<dyn HostCredentials>) -> Self {
        Self { executors, credentials }
    }
}

impl Handler<CheckAccess> for CheckAccessHandler {
    async fn handle(&self, CheckAccess { workspace, params }: CheckAccess) -> Result<Value, Refused> {
        channel_of(&self.executors, &workspace)?;
        let provider = provider(&params)?;
        let status = self.credentials.status(&workspace, provider, text(&params, "host")).await?;
        let none = |status: Value| json!({"status": status, "repo": null, "permission": null});
        if !status.installed || !status.signed_in {
            return Ok(none(status.to_json()));
        }
        let view = auth::SPECS.iter().find(|s| s.method == auth::LOOKUP_REPOSITORY).expect("lookupRepository has a spec");
        match relay(&self.executors, view, &params).await {
            Ok(answer) => Ok(json!({"status": status.to_json(), "permission": answer["repo"]["permission"], "repo": answer["repo"]})),
            Err(r) if r.code == exec_proto::Code::NotFound.as_str() => Ok(none(status.to_json())),
            Err(r) => Err(r),
        }
    }
}
