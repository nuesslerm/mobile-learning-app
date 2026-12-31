use super::{provider, PROVIDERS};
use crate::application::ports::HostCredentials;
use crate::application::refusal::{channel_of, Refused};
use agent_api_proto::text;
use rca_exec_channel::Executors;
use serde_json::{json, Value};
use std::sync::Arc;
use use_case::{Handler, Message};

/// Says how the machine is signed in to the named provider, or to both.
pub struct DiscoverProviders {
    pub workspace: String,
    pub params: Value,
}

impl Message for DiscoverProviders {
    type Output = Value;
    type Error = Refused;
}

pub struct DiscoverProvidersHandler {
    executors: Arc<dyn Executors>,
    credentials: Arc<dyn HostCredentials>,
}

impl DiscoverProvidersHandler {
    pub fn new(executors: Arc<dyn Executors>, credentials: Arc<dyn HostCredentials>) -> Self {
        Self { executors, credentials }
    }
}

impl Handler<DiscoverProviders> for DiscoverProvidersHandler {
    async fn handle(&self, DiscoverProviders { workspace, params }: DiscoverProviders) -> Result<Value, Refused> {
        channel_of(&self.executors, &workspace)?;
        let host = text(&params, "host");
        let named = text(&params, "provider");
        let wanted: Vec<&str> = match named {
            Some(_) => vec![provider(&params)?],
            None => PROVIDERS.to_vec(),
        };
        let mut providers = Vec::new();
        for name in wanted {
            providers.push(self.credentials.status(&workspace, name, host).await?.to_json());
        }
        Ok(json!({"providers": providers}))
    }
}
