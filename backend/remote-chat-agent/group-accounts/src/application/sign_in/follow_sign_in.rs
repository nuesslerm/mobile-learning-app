use super::sessions::{RespondError, Sessions};
use crate::application::failure::Failure;
use rca_agent_core::{EventSink, Following};
use std::sync::Arc;
use use_case::{Handler, Message};

/// Follows the events of one login from a `seq` on.
pub struct FollowSignIn {
    pub auth: String,
    pub after_seq: u64,
    pub sink: Arc<dyn EventSink>,
}

impl Message for FollowSignIn {
    /// The last `seq` of the login, and the stream to run once that is answered.
    type Output = (u64, Following);
    type Error = Failure;
}

pub struct FollowSignInHandler {
    sessions: Arc<Sessions>,
}

impl FollowSignInHandler {
    pub fn new(sessions: Arc<Sessions>) -> Self {
        Self { sessions }
    }
}

impl Handler<FollowSignIn> for FollowSignInHandler {
    async fn handle(&self, FollowSignIn { auth, after_seq, sink }: FollowSignIn) -> Result<(u64, Following), Failure> {
        let (seq, mut changes) = self.sessions.open(&auth).ok_or_else(|| RespondError::Unknown.of(&auth))?;
        let (sessions, topic, mut after) = (self.sessions.clone(), format!("provider.auth/{auth}"), after_seq);
        let job = Box::pin(async move {
            loop {
                let pending = sessions.events_after(&auth, after);
                for event in &pending {
                    after = event.seq;
                    if !sink.send_replay(event).await {
                        return;
                    }
                }
                if pending.is_empty() && changes.changed().await.is_err() {
                    return;
                }
            }
        });
        Ok((seq, Following { topic, job }))
    }
}
