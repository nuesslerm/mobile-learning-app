use super::wire::{claude_payload, codex_completion, steered_message};
use agent_api_agent::{lifecycle::{live_events, LifecycleEvent}, Role, ThreadEvent, TranscriptItem, TranscriptResult};
use agent_api_proto::Event;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

/// Which turn and message of the desktop a turn of the agent service is.
pub struct HistoryIdentity {
    pub turn: String,
    pub user_message: String,
    pub provider_config: Option<Value>,
}

type Identities = HashMap<String, HistoryIdentity>;

pub fn transcript_rows(
    chat: &str,
    transcript: &TranscriptResult,
    identities: &Identities,
) -> Vec<Value> {
    transcript
        .items
        .iter()
        .filter_map(|item| transcript_row(chat, &transcript.thread, item, identities))
        .collect()
}

/// What the events of a conversation said so far, by turn.
struct Replay<'a> {
    thread: &'a str,
    /// The turns whose answer came as the provider's own events.
    replies: HashSet<&'a str>,
    sessions: HashMap<&'a str, String>,
    output: HashMap<(&'a str, String), String>,
}

impl<'a> Replay<'a> {
    /// The message an event is in the app, for one that is a message there.
    fn content(&mut self, event: &Event, turn: &'a str, config: &Value) -> Result<Option<Value>, String> {
        let claude = config["provider"] == "claude";
        match event.kind.as_str() {
            "turn.provider_event" => {
                let LifecycleEvent::ProviderEvent { provider, thread_id, event: payload } = LifecycleEvent::from_event(event).map_err(|e| e.to_string())? else {
                    return Ok(None);
                };
                match provider.as_str() {
                    "claudeAgent" if claude => {
                        if payload["type"] == "assistant" {
                            self.replies.insert(turn);
                        }
                        Ok(Some(claude_payload(payload, config)))
                    }
                    "codex" if !claude => self.codex(turn, &thread_id, &payload),
                    _ => Ok(None),
                }
            }
            "tool.started" | "tool.output" | "tool.finished" if !claude => self.tool(event, turn),
            "turn.finished" if !claude => Ok(event.data.get("provider_completion").and_then(|completion| completed(config, completion))),
            _ => Ok(None),
        }
    }

    fn codex(&mut self, turn: &'a str, thread_id: &str, payload: &Value) -> Result<Option<Value>, String> {
        let content = match payload["type"].as_str() {
            Some("thread.started") => {
                self.sessions.insert(turn, thread_id.to_string());
                json!({"type":"system","session_id":thread_id})
            }
            Some("thread.goal.cleared") => {
                json!({"type":"codex_goal_cleared","session_id":thread_id,"threadId":payload["threadId"]})
            }
            Some("thread.goal.updated") => {
                json!({"type":"codex_goal_updated","session_id":thread_id,"goal":payload["goal"]})
            }
            Some("item.completed") if payload["item"]["type"] == "agentMessage" => {
                let text = payload["item"]["text"]
                    .as_str()
                    .ok_or("Codex assistant item has no text")?;
                self.replies.insert(turn);
                assistant(thread_id, text)
            }
            Some("item.completed") if payload["item"]["type"] == "plan" => {
                let item = &payload["item"];
                let (Some(id), Some(plan)) = (item["id"].as_str(), item["text"].as_str()) else { return Ok(None); };
                self.replies.insert(turn);
                content_message(thread_id, "assistant", json!({
                    "type":"tool_use","id":format!("{id}_plan"),"name":"ExitPlanMode","input":{"plan":plan}
                }))
            }
            Some("item.started" | "item.completed") if payload["item"]["type"] == "todo_list" => {
                let Some(message) = task_list_message(thread_id, payload) else {
                    return Ok(None);
                };
                message
            }
            _ => return Ok(None),
        };
        Ok(Some(content))
    }

    fn tool(&mut self, event: &Event, turn: &'a str) -> Result<Option<Value>, String> {
        let session = self.sessions.get(turn).map_or(self.thread, String::as_str);
        let content = match ThreadEvent::from_event(event).map_err(|error| error.to_string())? {
            ThreadEvent::ToolStarted { call, tool, args } if tool == "command" => {
                let Some(command) = args["command"].as_str() else {
                    return Ok(None);
                };
                self.output.insert((turn, call.clone()), String::new());
                content_message(session, "assistant", json!({
                    "type":"tool_use","id":call,"name":"Bash","input":{"command":command}
                }))
            }
            ThreadEvent::ToolOutput { call, data, .. } => {
                if let Some(output) = self.output.get_mut(&(turn, call)) {
                    output.push_str(&data);
                }
                return Ok(None);
            }
            ThreadEvent::ToolFinished { call, ok, .. } => {
                let Some(output) = self.output.remove(&(turn, call.clone())) else {
                    return Ok(None);
                };
                content_message(session, "user", json!({
                    "type":"tool_result","tool_use_id":call,"content":output,"is_error":!ok
                }))
            }
            _ => return Ok(None),
        };
        Ok(Some(content))
    }
}

/// How a Codex turn ended.
fn completed(config: &Value, completion: &Value) -> Option<Value> {
    if let Some(error) = completion.get("error") {
        let message = error["message"].as_str()?;
        let mut row = json!({
            "type":"error","content":message,"session_id":completion["thread_id"],"willRetry":false
        });
        if let Some(info) = error.get("codexErrorInfo") {
            row["errorInfo"] = info.clone();
        }
        Some(row)
    } else {
        let mut result = codex_completion(Some(config), completion);
        result["type"] = json!("result");
        result["session_id"] = completion["thread_id"].clone();
        result["usage"] = json!({
            "input_tokens": completion["usage"]["input_tokens"],
            "output_tokens": completion["usage"]["output_tokens"],
            "cache_read_input_tokens": completion["usage"]["cached_input_tokens"],
        });
        Some(result)
    }
}

pub fn event_rows(
    chat: &str,
    thread: &str,
    identities: &Identities,
    events: &[Event],
) -> Result<Vec<Value>, String> {
    let mut provider_rows = Vec::new();
    let mut replay = Replay { thread, replies: HashSet::new(), sessions: HashMap::new(), output: HashMap::new() };
    let times: HashMap<u64, &Value> = events
        .iter()
        .filter_map(|event| Some((event.seq, event.data.get("created_at")?)))
        .collect();
    for event in live_events(events) {
        let Some(turn) = event.turn.as_deref() else {
            continue;
        };
        let Some(identity) = identities.get(turn) else {
            continue;
        };
        if let Some((message, text)) = steered_message(event) {
            let mut row = row(chat, event.seq, &Role::User, Some(&identity.turn), Some(message), text.into());
            row["sender_id"] = json!("local");
            if let Some(config) = &identity.provider_config {
                row["model"] = config["model"].clone();
            }
            provider_rows.push((event.seq, row));
            continue;
        }
        let Some(config) = &identity.provider_config else {
            continue;
        };
        let Some(content) = replay.content(event, turn, config)? else {
            continue;
        };
        let mut row = row(
            chat,
            event.seq,
            &Role::Assistant,
            Some(&identity.turn),
            None,
            content.to_string(),
        );
        row["is_resumable_message"] = json!(0);
        provider_rows.push((event.seq, row));
    }

    let transcript = TranscriptResult::fold(thread, events);
    for item in &transcript.items {
        let TranscriptItem::Message {
            seq, turn, role, ..
        } = item
        else {
            continue;
        };
        if *role == Role::Assistant
            && turn
                .as_deref()
                .is_some_and(|turn| replay.replies.contains(turn))
        {
            continue;
        }
        if let Some(row) = transcript_row(chat, thread, item, identities) {
            provider_rows.push((*seq, row));
        }
    }
    provider_rows.sort_unstable_by_key(|(seq, _)| *seq);
    Ok(provider_rows
        .into_iter()
        .map(|(seq, mut row)| {
            if let Some(&time) = times.get(&seq) {
                row["created_at"] = time.clone();
                row["sent_at"] = time.clone();
            }
            row
        })
        .collect())
}

fn assistant(thread: &str, text: &str) -> Value {
    content_message(thread, "assistant", json!({"type":"text","text":text}))
}

fn task_list_message(session: &str, payload: &Value) -> Option<Value> {
    let item = &payload["item"];
    let call = item["id"].as_str()?;
    if payload["type"] == "item.started" {
        return Some(content_message(session, "assistant", json!({
            "type":"tool_use","id":call,"name":"TaskList","input":{}
        })));
    }
    let tasks: Vec<_> = item["items"].as_array()?.iter().enumerate().map(|(index, task)| {
        let status = if task["completed"].as_bool()? { "completed" } else { "pending" };
        Some(json!({"id":(index + 1).to_string(),"subject":task["text"].as_str()?,"status":status}))
    }).collect::<Option<_>>()?;
    Some(content_message(session, "user", json!({
        "type":"tool_result","tool_use_id":call,"content":json!(tasks).to_string(),"is_error":false
    })))
}

fn content_message(session: &str, role: &str, item: Value) -> Value {
    json!({
        "type":role,"session_id":session,
        "message":{"role":role,"content":[item]}
    })
}

fn transcript_row(
    chat: &str,
    thread: &str,
    item: &TranscriptItem,
    identities: &Identities,
) -> Option<Value> {
    let TranscriptItem::Message {
        seq,
        turn,
        role,
        text,
    } = item
    else {
        return None;
    };
    let identity = turn.as_deref().and_then(|id| identities.get(id));
    let turn = identity.map(|it| it.turn.as_str()).or(turn.as_deref());
    let (content, user_message) = match role {
        Role::User => (text.clone(), identity.map(|it| it.user_message.as_str())),
        Role::Assistant => (assistant(thread, text).to_string(), None),
    };
    let mut row = row(chat, *seq, role, turn, user_message, content);
    if let Some(config) = identity
        .and_then(|it| it.provider_config.as_ref())
        .filter(|_| *role == Role::User)
    {
        row["model"] = config["model"].clone();
        row["sender_id"] = json!("local");
    }
    Some(row)
}

fn row(
    chat: &str,
    seq: u64,
    role: &Role,
    turn: Option<&str>,
    message_id: Option<&str>,
    content: String,
) -> Value {
    let id = message_id
        .map(str::to_owned)
        .unwrap_or_else(|| format!("{chat}:{seq}"));
    json!({
        "id":id,"session_id":chat,"role":role,"content":content,
        "turn_id":turn,"transcript_rowid":seq,
        "sdk_message_id":null,"last_assistant_message_id":null,"created_at":null,"sent_at":null,
        "full_message":null,"cancelled_at":null,"model":null,"is_resumable_message":null,"queue_order":null,
        "sender_id":null,"sender_session_id":null,"sender_api_key_name":null,"sender_source":null,
    })
}
