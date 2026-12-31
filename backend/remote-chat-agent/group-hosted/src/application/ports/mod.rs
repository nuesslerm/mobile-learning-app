//! The credentials port: what the service may know of the executor machine's provider sign-in. A status is the account and the scopes, a sign-in
//! is the code and the address the person opens; there is no field a token could travel in, so the adapter drops whatever else an answer holds.
use super::refusal::Refused;
use async_trait::async_trait;
use serde_json::{json, Value};

#[derive(Debug, Clone, PartialEq)]
pub struct ProviderStatus {
    pub provider: String,
    pub installed: bool,
    pub signed_in: bool,
    pub host: String,
    pub account: Option<String>,
    pub scopes: Vec<String>,
}

impl ProviderStatus {
    pub fn to_json(&self) -> Value {
        json!({"provider": self.provider, "installed": self.installed, "signed_in": self.signed_in, "host": self.host, "account": self.account, "scopes": self.scopes})
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SignInPrompt {
    pub flow: String,
    pub provider: String,
    pub host: String,
    pub user_code: String,
    pub verification_uri: String,
}

impl SignInPrompt {
    pub fn to_json(&self) -> Value {
        json!({"flow": self.flow, "provider": self.provider, "host": self.host, "user_code": self.user_code, "verification_uri": self.verification_uri})
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum SignInState {
    Pending,
    SignedIn { account: Option<String> },
    Failed { message: String },
}

impl SignInState {
    pub fn to_json(&self, flow: &str) -> Value {
        match self {
            SignInState::Pending => json!({"flow": flow, "state": "pending"}),
            SignInState::SignedIn { account } => json!({"flow": flow, "state": "signed_in", "account": account}),
            SignInState::Failed { message } => json!({"flow": flow, "state": "failed", "message": message}),
        }
    }
}

/// The provider sign-in of the machine that runs a workspace's executor.
#[async_trait]
pub trait HostCredentials: Send + Sync {
    async fn status(&self, workspace: &str, provider: &str, host: Option<&str>) -> Result<ProviderStatus, Refused>;
    async fn sign_in_start(&self, workspace: &str, provider: &str, host: Option<&str>) -> Result<SignInPrompt, Refused>;
    async fn sign_in_wait(&self, workspace: &str, provider: &str, flow: &str, timeout_ms: Option<u64>) -> Result<SignInState, Refused>;
    /// Whether a sign-in in progress was stopped.
    async fn sign_in_cancel(&self, workspace: &str, provider: &str, flow: &str) -> Result<bool, Refused>;
}
