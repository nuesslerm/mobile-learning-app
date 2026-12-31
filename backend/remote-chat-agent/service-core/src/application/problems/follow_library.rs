use agent_api_proto::Event;
use rca_agent_core::{EventSink, Following};
use serde_json::Value;
use std::convert::Infallible;
use std::sync::Arc;
use super::Problems;
use tokio::sync::broadcast;
use use_case::{Handler, Message};

/// Follows the changes of the library; a reader that falls behind is sent the library again.
pub struct FollowLibrary {
    pub sink: Arc<dyn EventSink>,
}

impl Message for FollowLibrary {
    /// The library, and the stream to run once that is answered.
    type Output = (Value, Following);
    type Error = Infallible;
}

pub struct FollowLibraryHandler {
    problems: Arc<Problems>,
}

impl FollowLibraryHandler {
    pub fn new(problems: Arc<Problems>) -> Self {
        Self { problems }
    }
}

impl Handler<FollowLibrary> for FollowLibraryHandler {
    async fn handle(&self, FollowLibrary { sink }: FollowLibrary) -> Result<(Value, Following), Infallible> {
        let mut events = self.problems.changes();
        let snapshot = self.problems.snapshot();
        let mut seq = snapshot["seq"].as_u64().unwrap_or_default();
        let owner = self.problems.clone();
        let job = Box::pin(async move {
            loop {
                let event = match events.recv().await {
                    Ok(e) => e,
                    Err(broadcast::error::RecvError::Lagged(_)) => {
                        let value = owner.snapshot();
                        Arc::new(Event {
                            seq: value["seq"].as_u64().unwrap_or_default(),
                            thread: None,
                            turn: None,
                            kind: "problem.snapshot".into(),
                            data: value.as_object().cloned().unwrap_or_default(),
                        })
                    }
                    Err(_) => return,
                };
                if event.seq <= seq {
                    continue;
                }
                seq = event.seq;
                if !sink.send_replay(&event).await {
                    return;
                }
            }
        });
        Ok((snapshot, Following { topic: "problems".into(), job }))
    }
}
