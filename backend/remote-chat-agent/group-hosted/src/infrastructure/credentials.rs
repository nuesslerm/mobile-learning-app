use crate::application::ports::{HostCredentials, ProviderStatus, SignInPrompt, SignInState};
use crate::application::refusal::{channel_of, refuse, Refused};
use async_trait::async_trait;
use rca_exec_channel::Executors;
use serde_json::{json, Map, Value};
use std::sync::Arc;

/// The port over the executor channel: the `hosted_auth_*` actions of the workspace's executor.
pub struct ExecutorCredentials {
    executors: Arc<dyn Executors>,
}

impl ExecutorCredentials {
    pub fn new(executors: Arc<dyn Executors>) -> ExecutorCredentials {
        ExecutorCredentials { executors }
    }

    async fn ask(&self, workspace: &str, action: &str, args: Map<String, Value>) -> Result<Value, Refused> {
        Ok(channel_of(&self.executors, workspace)?.call(action, Value::Object(args)).await?.result)
    }
}

fn args(provider: &str, host: Option<&str>) -> Map<String, Value> {
    let mut a = Map::new();
    a.insert("provider".into(), json!(provider));
    if let Some(host) = host {
        a.insert("host".into(), json!(host));
    }
    a
}

fn string(v: &Value, key: &str) -> Result<String, Refused> {
    v.get(key).and_then(Value::as_str).map(str::to_string).ok_or_else(|| refuse("BAD_EXECUTOR_ANSWER", format!("the executor's answer has no `{key}`")))
}

#[async_trait]
impl HostCredentials for ExecutorCredentials {
    async fn status(&self, workspace: &str, provider: &str, host: Option<&str>) -> Result<ProviderStatus, Refused> {
        let v = self.ask(workspace, exec_hosted::AUTH_STATUS, args(provider, host)).await?;
        Ok(ProviderStatus {
            provider: string(&v, "provider")?,
            installed: v["installed"].as_bool().unwrap_or(false),
            signed_in: v["signed_in"].as_bool().unwrap_or(false),
            host: string(&v, "host")?,
            account: v["account"].as_str().map(str::to_string),
            scopes: v["scopes"].as_array().map(|s| s.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default(),
        })
    }

    async fn sign_in_start(&self, workspace: &str, provider: &str, host: Option<&str>) -> Result<SignInPrompt, Refused> {
        let v = self.ask(workspace, exec_hosted::AUTH_LOGIN_START, args(provider, host)).await?;
        Ok(SignInPrompt { flow: string(&v, "flow")?, provider: string(&v, "provider")?, host: string(&v, "host")?, user_code: string(&v, "user_code")?, verification_uri: string(&v, "verification_uri")? })
    }

    async fn sign_in_wait(&self, workspace: &str, provider: &str, flow: &str, timeout_ms: Option<u64>) -> Result<SignInState, Refused> {
        let mut a = args(provider, None);
        a.insert("flow".into(), json!(flow));
        if let Some(t) = timeout_ms {
            a.insert("timeout_ms".into(), json!(t));
        }
        let v = self.ask(workspace, exec_hosted::AUTH_LOGIN_WAIT, a).await?;
        match v["state"].as_str() {
            Some("pending") => Ok(SignInState::Pending),
            Some("signed_in") => Ok(SignInState::SignedIn { account: v["account"].as_str().map(str::to_string) }),
            Some("failed") => Ok(SignInState::Failed { message: v["message"].as_str().unwrap_or("the sign-in failed").to_string() }),
            _ => Err(refuse("BAD_EXECUTOR_ANSWER", "the executor's answer has no known `state`")),
        }
    }

    async fn sign_in_cancel(&self, workspace: &str, provider: &str, flow: &str) -> Result<bool, Refused> {
        let mut a = args(provider, None);
        a.insert("flow".into(), json!(flow));
        Ok(self.ask(workspace, exec_hosted::AUTH_LOGIN_CANCEL, a).await?["cancelled"].as_bool().unwrap_or(false))
    }
}
