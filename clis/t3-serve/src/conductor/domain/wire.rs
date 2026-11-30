use agent_api_agent::{events::KINDS, lifecycle::LifecycleEvent, FinishReason, Role, ThreadEvent};
use agent_api_proto::Event;
use serde_json::{json, Value};

#[derive(Default)]
pub struct Opening(Option<Event>);

impl Opening {
    pub fn order(&mut self, mut event: Event) -> [Option<Event>; 2] {
        if event.kind == "turn.started" {
            return [self.0.replace(event), None];
        }
        let Some(mut started) = self.0.take() else {
            return [Some(event), None];
        };
        if event.kind == "message.delta"
            && event.data.get("role").and_then(Value::as_str) == Some("user")
        {
            std::mem::swap(&mut started.seq, &mut event.seq);
            [Some(event), Some(started)]
        } else {
            [Some(started), Some(event)]
        }
    }
}

pub struct TurnIdentity<'a> {
    pub chat: &'a str,
    pub turn: &'a str,
    pub user_message: &'a str,
    pub config: Option<&'a Value>,
    pub provider_events: bool,
}

impl TurnIdentity<'_> {
    pub fn project(&self, event: &Event) -> Result<Option<Value>, String> {
        let Some(thread) = event.thread.as_deref() else {
            return Ok(None);
        };
        let id = format!("{}:{}", self.turn, event.seq);
        if event.kind == "turn.provider_event" {
            let provider = LifecycleEvent::from_event(event).map_err(|e| e.to_string())?;
            return match provider {
                LifecycleEvent::ProviderEvent {
                    provider,
                    thread_id,
                    event,
                } if self.provider_events && provider == "codex" => {
                    Ok(Some(self.agent_notification(event, &thread_id, &id)))
                }
                _ => Ok(None),
            };
        }
        if !KINDS.contains(&event.kind.as_str()) {
            return Ok(None);
        }
        let kind = ThreadEvent::from_event(event).map_err(|e| e.to_string())?;
        let raw = match kind {
            ThreadEvent::TurnStarted {}
            | ThreadEvent::MessageDelta {
                role: Role::Assistant,
                ..
            } if self.provider_events => return Ok(None),
            ThreadEvent::TurnStarted {} => json!({"type":"turn.started"}),
            ThreadEvent::MessageDelta {
                role: Role::User,
                text,
                ..
            } => {
                let mut event = json!({
                    "type":"userMessage","id":self.user_message,"message":text,
                    "state":"sent","turnId":self.turn,"senderId":"local","eventId":id
                });
                if let Some(config) = self.config {
                    event["config"] = config.clone();
                }
                return Ok(Some(self.notification(event)));
            }
            ThreadEvent::MessageDelta {
                role: Role::Assistant,
                text,
                ..
            } => json!({
                "type":"item.completed","item":{"type":"agentMessage","id":id,
                    "text":text,"phase":"final_answer","memoryCitation":null}
            }),
            ThreadEvent::TurnFinished {
                reason: FinishReason::Completed,
                ..
            } => json!({"type":"turn.completed"}),
            ThreadEvent::TurnFinished { reason, .. } => json!({
                "type":"turn.failed","error":{"message":format!("RCA turn ended: {reason:?}")}
            }),
            _ => return Ok(None),
        };
        Ok(Some(self.agent_notification(raw, thread, &id)))
    }

    fn agent_notification(&self, raw: Value, thread: &str, id: &str) -> Value {
        self.notification(json!({
            "type":"agent","rawPayload":{"event":raw,"thread_id":thread},
            "userMessageId":self.user_message,"turnId":self.turn,"eventId":id
        }))
    }

    fn notification(&self, event: Value) -> Value {
        let line = json!({"jsonrpc":"2.0","method":"sessionEventNotification","params":{
            "type":"session_event_notification","id": self.chat,"event":event,"runnerEvent":event
        }});
        json!({"type":"event","event":"rpc_from_sidecar","payload":{"line":line.to_string()}})
    }
}
