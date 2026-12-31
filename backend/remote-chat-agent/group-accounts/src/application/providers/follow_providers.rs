use super::view;
use crate::application::sign_in::sessions::Sessions;
use agent_api_accounts::{self as api, ProviderView};
use rca_agent_core::{EventSink, Following};
use std::convert::Infallible;
use std::sync::Arc;
use std::time::Duration;
use use_case::{Handler, Message};

/// How often the providers are looked at again: a login the CLI finishes on its own is seen by reading the executor's credential files.
const WATCH_EVERY: Duration = Duration::from_secs(2);

/// Follows the providers: the list as it is, and the whole list again whenever it differs from the last one sent.
pub struct FollowProviders {
    pub sink: Arc<dyn EventSink>,
}

impl Message for FollowProviders {
    type Output = Following;
    type Error = Infallible;
}

pub struct FollowProvidersHandler {
    sessions: Arc<Sessions>,
}

impl FollowProvidersHandler {
    pub fn new(sessions: Arc<Sessions>) -> Self {
        Self { sessions }
    }
}

impl Handler<FollowProviders> for FollowProvidersHandler {
    async fn handle(&self, FollowProviders { sink }: FollowProviders) -> Result<Following, Infallible> {
        let sessions = self.sessions.clone();
        let job = Box::pin(async move {
            let (mut seq, mut last) = (0u64, None::<Vec<ProviderView>>);
            loop {
                let now = view::all(&sessions).await;
                if last.as_ref() != Some(&now) {
                    seq += 1;
                    if !sink.send_replay(&api::providers_event(seq, &now)).await {
                        return;
                    }
                    last = Some(now);
                }
                waits::pace_async("the providers are looked at again", WATCH_EVERY).await;
            }
        });
        Ok(Following { topic: "provider".into(), job })
    }
}
