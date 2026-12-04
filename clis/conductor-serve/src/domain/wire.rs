use agent_api_agent::{events::KINDS, lifecycle::LifecycleEvent, FinishReason, Role, ThreadEvent};
use agent_api_proto::Event;
use serde_json::{json, Value};

#[derive(Default)]
pub struct NotificationOrder(Option<Event>);

impl NotificationOrder {
    pub fn order(&mut self, mut event: Event) -> [Option<Event>; 2] {
        if event.kind == "turn.started" || checkpoint_end(&event) {
            return [self.0.replace(event), None];
        }
        let Some(mut deferred) = self.0.take() else {
            return [Some(event), None];
        };
        let user_message = event.kind == "message.delta"
            && event.data.get("role").and_then(Value::as_str) == Some("user");
        let swap = (deferred.kind == "turn.started" && user_message)
            || (checkpoint_end(&deferred) && event.kind == "turn.finished");
        if swap {
            std::mem::swap(&mut deferred.seq, &mut event.seq);
            [Some(event), Some(deferred)]
        } else {
            [Some(deferred), Some(event)]
        }
    }
}

fn checkpoint_end(event: &Event) -> bool {
    event.kind == "turn.checkpoint_created"
        && event.data.get("phase").and_then(Value::as_str) == Some("end")
}

pub fn command_approval(chat: &str, approval: &str, args: &Value) -> Option<Value> {
    let command = args["command"].as_str()?;
    let mut input = json!({"command":command});
    if let Some(cwd) = args["cwd"].as_str() {
        input["cwd"] = json!(cwd);
    }
    Some(json!({
        "sessionId":chat,"toolUseId":approval,"toolName":"Bash","toolInput":input,
        "decisionReason":args["reason"].as_str()
    }))
}

pub fn question_request(chat: &str, questions: &Value) -> Option<Value> {
    let questions: Vec<_> = questions.as_array()?.iter().map(|question| {
        let options: Vec<_> = question["options"].as_array().into_iter().flatten()
            .filter_map(|option| option["label"].as_str()).collect();
        json!({
            "question":question["question"],"options":options,"id":question["id"],
            "header":question["header"],"richOptions":question["options"],
            "isOther":question["isOther"],"isSecret":question["isSecret"]
        })
    }).collect();
    (!questions.is_empty()).then(|| json!({"sessionId":chat,"questions":questions}))
}

pub fn sidecar_request(id: i64, method: &str, params: Value) -> Value {
    let line = json!({"jsonrpc":"2.0","id":id,"method":method,"params":params}).to_string();
    json!({"type":"event","event":"rpc_from_sidecar","payload":{"line":line}})
}

pub fn plan_state(chat: &str, plan: Option<&str>) -> Value {
    let line = json!({"jsonrpc":"2.0","method":"sessionStateNotification","params":{
        "type":"session_state_notification","id":chat,"updatedLiveState":{"proposedPlan":plan}
    }}).to_string();
    json!({"type":"event","event":"rpc_from_sidecar","payload":{"line":line}})
}

pub fn steered_message(event: &Event) -> Option<(&str, &str)> {
    if event.kind != "turn.steered" {
        return None;
    }
    Some((
        event.data.get("client_message_id")?.as_str()?,
        event.data.get("prompt")?.as_str()?,
    ))
}

pub struct TurnIdentity<'a> {
    pub chat: &'a str,
    pub turn: &'a str,
    pub user_message: &'a str,
    pub config: Option<&'a Value>,
    pub provider_events: bool,
}

impl TurnIdentity<'_> {
    pub fn working_status(&self, event: &Event) -> Result<Option<[Value; 2]>, String> {
        if !self.provider_events
            || !self.config.is_some_and(|config| config["provider"] == "claude")
            || event.kind != "message.delta"
        {
            return Ok(None);
        }
        let delta = ThreadEvent::from_event(event).map_err(|error| error.to_string())?;
        if !matches!(delta, ThreadEvent::MessageDelta { role: Role::User, .. }) {
            return Ok(None);
        }
        Ok(Some([
            self.sidecar_notification("sessionStateNotification", json!({
                "type":"session_state_notification","id":self.chat,
                "updatedLiveState":{"status":"working","pendingSteerMessageIds":[]}
            })),
            self.sidecar_notification("sessionStatusNotification", json!({
                "type":"session_status_notification","id":self.chat,"agentType":"claude",
                "status":"working","pendingSteerMessageIds":[]
            })),
        ]))
    }

    pub fn interruption(&self, event: &Event) -> Result<Option<[Value; 3]>, String> {
        if event.kind != "turn.finished" {
            return Ok(None);
        }
        let finished = ThreadEvent::from_event(event).map_err(|error| error.to_string())?;
        if !matches!(finished, ThreadEvent::TurnFinished {
            reason: FinishReason::Interrupted, cause: None, ..
        }) {
            return Ok(None);
        }

        let agent = self
            .config
            .and_then(|config| config["provider"].as_str())
            .unwrap_or("codex");
        let error = "aborted by user";
        let state = json!({
            "status":"idle","error":error,"backgroundTasks":[],"waitingSince":null,"pendingSteerMessageIds":[]
        });
        let live_state = self.sidecar_notification("sessionStateNotification", json!({
            "type":"session_state_notification","id":self.chat,"updatedLiveState":state
        }));
        let query_error = self.sidecar_notification("queryError", json!({
            "type":"error","id":self.chat,"agentType":agent,"error":error
        }));
        let status = self.sidecar_notification("sessionStatusNotification", json!({
            "type":"session_status_notification","id":self.chat,"agentType":agent,"status":"idle",
            "backgroundTasks":[],"waitingSince":null,"pendingSteerMessageIds":[]
        }));
        Ok(Some([live_state, query_error, status]))
    }

    pub fn terminal_status(&self, event: &Event) -> Result<Option<[Value; 2]>, String> {
        let provider = self.config.and_then(|config| config["provider"].as_str()).unwrap_or("codex");
        if event.kind != "turn.finished" || !self.provider_events {
            return Ok(None);
        }
        let finished = ThreadEvent::from_event(event).map_err(|error| error.to_string())?;
        match (provider, finished) {
            ("codex", ThreadEvent::TurnFinished { reason: FinishReason::Completed, provider_completion: Some(_), .. })
            | ("claude", ThreadEvent::TurnFinished { reason: FinishReason::Completed | FinishReason::Failed, .. }) => {}
            _ => return Ok(None),
        }
        Ok(Some([
            self.sidecar_notification("sessionStateNotification", json!({
                "type":"session_state_notification","id":self.chat,"updatedLiveState":{"status":"idle"}
            })),
            self.sidecar_notification("sessionStatusNotification", json!({
                "type":"session_status_notification","id":self.chat,"agentType":provider,"status":"idle"
            })),
        ]))
    }

    pub fn project(&self, event: &Event) -> Result<Option<Value>, String> {
        let Some(thread) = event.thread.as_deref() else {
            return Ok(None);
        };
        let id = format!("{}:{}", self.turn, event.seq);
        if let Some((message, text)) = steered_message(event) {
            return Ok(Some(self.user_message(message, text, &id)));
        }
        let claude = self.config.filter(|config| config["provider"] == "claude");
        if event.kind == "turn.provider_event" {
            let LifecycleEvent::ProviderEvent {
                provider,
                thread_id,
                event,
            } = LifecycleEvent::from_event(event).map_err(|error| error.to_string())?
            else {
                return Ok(None);
            };
            if provider == "codex" && matches!(event["type"].as_str(),
                Some("thread.token_usage.updated" | "account.rate_limits.updated"))
            {
                return Ok(None);
            }
            return Ok(match (self.provider_events, provider.as_str(), claude) {
                (true, "codex", None) => Some(self.agent_notification(event, &thread_id, &id)),
                (true, "claudeAgent", Some(config)) => {
                    Some(self.raw_notification(claude_payload(event, config), &id))
                }
                _ => None,
            });
        }
        if event.kind == "turn.checkpoint_created" {
            let checkpoint = LifecycleEvent::from_event(event).map_err(|e| e.to_string())?;
            if let LifecycleEvent::CheckpointCreated {
                phase,
                reference,
                commit,
                changes,
            } = checkpoint
            {
                let id_for_renderer = reference
                    .strip_prefix("refs/conductor-checkpoints/")
                    .unwrap_or(&commit);
                let mut checkpoint = json!({
                    "type":"checkpointCreated","checkpointType":phase,"refPath":reference,
                    "checkpointId":id_for_renderer,"turnId":self.turn,"eventId":id
                });
                if let Some(changes) = changes {
                    checkpoint["diff"] = json!(changes);
                }
                return Ok(Some(self.notification(checkpoint)));
            }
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
                return Ok(Some(self.user_message(self.user_message, &text, &id)));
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
                provider_completion,
                ..
            } => {
                if claude.is_some() && self.provider_events {
                    return Ok(None);
                }
                if let Some(completion) = provider_completion
                    .as_ref()
                    .filter(|_| self.provider_events)
                {
                    if let Some(provider_thread) = completion["thread_id"].as_str() {
                        return Ok(Some(self.agent_notification(
                            codex_completion(self.config, completion),
                            provider_thread,
                            &id,
                        )));
                    }
                }
                json!({"type":"turn.completed"})
            }
            ThreadEvent::TurnFinished { reason: FinishReason::Failed, .. }
                if claude.is_some() && self.provider_events => {
                return Ok(None);
            }
            ThreadEvent::TurnFinished { reason, provider_completion, .. } => {
                if let Some(completion) = provider_completion.as_ref().filter(|_| self.provider_events) {
                    if let (Some(provider_thread), Some(error)) = (
                        completion["thread_id"].as_str(), completion.get("error"),
                    ) {
                        return Ok(Some(self.agent_notification(
                            json!({"type":"turn.failed","error":error}), provider_thread, &id,
                        )));
                    }
                }
                json!({"type":"turn.failed","error":{"message":format!("RCA turn ended: {reason:?}")}})
            }
            _ => return Ok(None),
        };
        Ok(Some(self.agent_notification(raw, thread, &id)))
    }

    fn user_message(&self, message: &str, text: &str, event_id: &str) -> Value {
        let mut event = json!({
            "type":"userMessage","id":message,"message":text,
            "state":"sent","turnId":self.turn,"senderId":"local","eventId":event_id
        });
        if let Some(config) = self.config {
            event["config"] = config.clone();
        }
        self.notification(event)
    }

    fn agent_notification(&self, raw: Value, thread: &str, id: &str) -> Value {
        self.raw_notification(json!({"event":raw,"thread_id":thread}), id)
    }

    fn raw_notification(&self, raw: Value, id: &str) -> Value {
        self.notification(json!({
            "type":"agent","rawPayload":raw,
            "userMessageId":self.user_message,"turnId":self.turn,"eventId":id
        }))
    }

    fn notification(&self, event: Value) -> Value {
        self.sidecar_notification("sessionEventNotification", json!({
            "type":"session_event_notification","id":self.chat,"event":event,"runnerEvent":event
        }))
    }

    fn sidecar_notification(&self, method: &str, params: Value) -> Value {
        let line = json!({"jsonrpc":"2.0","method":method,"params":params}).to_string();
        json!({"type":"event","event":"rpc_from_sidecar","payload":{"line":line}})
    }
}

pub fn codex_usage<'a>(chat: &str, events: impl Iterator<Item = &'a Event>) -> Result<Value, String> {
    let mut usage = None;
    let mut limits = None;
    for event in events.filter(|event| event.kind == "turn.provider_event") {
        let LifecycleEvent::ProviderEvent { provider, event, .. } =
            LifecycleEvent::from_event(event).map_err(|error| error.to_string())?
        else { continue };
        if provider == "codex" {
            match event["type"].as_str() {
                Some("thread.token_usage.updated") => usage = event.get("tokenUsage").cloned(),
                Some("account.rate_limits.updated") => limits = event.get("rateLimits").cloned(),
                _ => {}
            }
        }
    }
    let mut result = json!({"id":chat,"type":"context_usage","agentType":"codex"});
    let mut context = serde_json::Map::new();
    if let Some(usage) = usage {
        let last = &usage["last"];
        for field in ["totalTokens", "inputTokens", "cachedInputTokens", "outputTokens", "reasoningOutputTokens"] {
            if let Some(count) = last[field].as_u64() {
                context.insert(field.into(), json!(count));
            }
        }
        if let Some(window) = usage["modelContextWindow"].as_u64().filter(|window| *window > 0) {
            context.insert("modelContextWindow".into(), json!(window));
            if let Some(tokens) = last["totalTokens"].as_u64() {
                context.insert("percentUsed".into(), json!((tokens as f64 / window as f64) * 100.0));
            }
        }
    }
    if let Some(limits) = limits {
        let limits = ["limitName", "primary", "secondary", "planType"].into_iter()
            .filter_map(|field| limits.get(field).filter(|value| !value.is_null())
                .map(|value| (field.into(), value.clone())))
            .collect::<serde_json::Map<_, _>>();
        if !limits.is_empty() {
            context.insert("rateLimits".into(), Value::Object(limits));
        }
    }
    if !context.is_empty() {
        result["contextUsageData"] = Value::Object(context);
    }
    Ok(result)
}

pub fn codex_completion(config: Option<&Value>, completion: &Value) -> Value {
    let config = config.unwrap_or(&Value::Null);
    let settings = &completion["settings"];
    json!({
        "type": "turn.completed",
        "conductor_sdk_metadata": {
            "requestedModel": config["model"],
            "requestedReasoningEffort": config["thinkingLevel"],
            "requestedServiceTier": null,
            "requestedFastMode": config["fastMode"].as_bool().unwrap_or(false),
            "requestedThinkingLevel": config["thinkingLevel"],
            "model": settings["model"],
            "modelProvider": settings["modelProvider"],
            "reasoningEffort": settings["reasoningEffort"],
            "serviceTier": settings["serviceTier"],
        },
        "usage": completion["usage"],
    })
}

pub fn claude_payload(mut payload: Value, config: &Value) -> Value {
    match payload["type"].as_str() {
        Some("assistant") => {
            if let Some(tokens) = claude_usage_tokens(&payload["message"]["usage"]) {
                payload["conductor_sdk_metadata"] = json!({
                    "usage":{"context":{"usedTokens":tokens}}
                });
            }
        }
        Some("result") => {
            let model_usage = payload["modelUsage"]
                .as_object()
                .filter(|models| models.len() == 1)
                .and_then(|models| models.iter().next());
            let model = model_usage.map(|(model, _)| model);
            let window = model_usage.and_then(|(_, usage)| usage["contextWindow"].as_u64());
            let mut usage = json!({});
            if let Some(cost) = payload["total_cost_usd"].as_f64() {
                usage["costUsd"] = json!(cost);
            }
            if let Some(tokens) = claude_usage_tokens(&payload["usage"]) {
                usage["tokens"] = json!(tokens);
                usage["context"] = json!({"usedTokens":tokens});
                if let Some(window) = window {
                    usage["context"]["windowTokens"] = json!(window);
                }
            }
            let mut metadata = json!({
                "requestedReasoningEffort":config["thinkingLevel"],
                "requestedFastMode":config["fastMode"].as_bool().unwrap_or(false),
                "serviceTier":payload["service_tier"],
                "speed":payload["usage"]["speed"],
                "isForeignResult":false,
                "usage":usage,
            });
            if let Some(requested) = config["model"].as_str() {
                metadata["requestedModel"] = json!(requested);
            }
            if let Some(thinking) = config["thinkingLevel"].as_str() {
                metadata["requestedThinkingLevel"] = json!(thinking);
            }
            if let Some(model) = model {
                metadata["model"] = json!(model);
            }
            payload["conductor_sdk_metadata"] = metadata;
        }
        _ => {}
    }
    payload
}

fn claude_usage_tokens(usage: &Value) -> Option<u64> {
    let input = usage["input_tokens"].as_u64()?;
    Some(
        [
            "output_tokens",
            "cache_read_input_tokens",
            "cache_creation_input_tokens",
        ]
        .into_iter()
        .filter_map(|field| usage[field].as_u64())
        .fold(input, u64::saturating_add),
    )
}
