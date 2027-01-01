//! The wire of `codex app-server` over stdio (`docs/solutions/architecture/codex-app-server-protocol.md`): one JSON object a line, no `jsonrpc` field.
//! The requests a session sends, what an inbound line is, and what a thread's notifications mean as the neutral events a client shows. Pure.
use super::driver::TurnRequest;
use super::translate::ExecEvent;
use serde_json::{json, Value};
use std::collections::HashSet;

/// What the person said to a request of the CLI that waits for them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Accept,
    AcceptForSession,
    AcceptEditsForSession,
    Decline,
    Cancel,
}

impl Verdict {
    fn word(self) -> &'static str {
        match self {
            Verdict::Accept => "accept",
            Verdict::AcceptForSession => "acceptForSession",
            Verdict::Decline | Verdict::AcceptEditsForSession => "decline",
            Verdict::Cancel => "cancel",
        }
    }
}

fn line(value: Value) -> String {
    value.to_string()
}

pub fn initialize(id: u64) -> String {
    line(json!({"id": id, "method": "initialize", "params": {"clientInfo": {"name": "rca", "title": "rca", "version": "1.0.0"}, "capabilities": {"experimentalApi": true}}}))
}

pub fn background_terminals(id: u64, thread: &str, cursor: Option<&str>) -> String {
    line(json!({"id": id, "method": "thread/backgroundTerminals/list", "params": {"threadId": thread, "cursor": cursor}}))
}

pub fn terminate_background_terminal(id: u64, thread: &str, process: &str) -> String {
    line(json!({"id": id, "method": "thread/backgroundTerminals/terminate", "params": {"threadId": thread, "processId": process}}))
}

pub fn initialized() -> String {
    line(json!({"method": "initialized"}))
}

pub fn thread_start(id: u64, model: Option<&str>) -> String {
    let params = model.map_or_else(|| json!({}), |m| json!({"model": m}));
    line(json!({"id": id, "method": "thread/start", "params": params}))
}

pub fn thread_resume(id: u64, thread: &str) -> String {
    line(json!({"id": id, "method": "thread/resume", "params": {"threadId": thread}}))
}

pub fn thread_rollback(id: u64, thread: &str, count: usize) -> String {
    line(json!({"id":id,"method":"thread/rollback","params":{"threadId":thread,"numTurns":count}}))
}

pub fn thread_goal_get(id: u64, thread: &str) -> String {
    line(json!({"id":id,"method":"thread/goal/get","params":{"threadId":thread}}))
}

pub fn thread_goal_clear(id: u64, thread: &str) -> String {
    line(json!({"id":id,"method":"thread/goal/clear","params":{"threadId":thread}}))
}

pub fn thread_goal_set(id: u64, thread: &str, status: &str, objective: Option<&str>) -> String {
    let mut params = json!({"threadId":thread,"status":status});
    if let Some(objective) = objective {
        params["objective"] = json!(objective);
    }
    line(json!({"id":id,"method":"thread/goal/set","params":params}))
}

pub fn thread_unarchive(id: u64, thread: &str) -> String {
    line(json!({"id": id, "method": "thread/unarchive", "params": {"threadId": thread}}))
}

fn text_input(text: &str) -> Value {
    json!([{"type": "text", "text": text, "text_elements": []}])
}

/// The approval policy and sandbox a turn runs under: a plan only reads, the mode that asks has the CLI ask for what it does not trust, the mode
/// that accepts edits asks only when the CLI wants more than its workspace, and full access never asks.
fn policy(req: &TurnRequest) -> (&'static str, Value) {
    match (req.interaction_mode.as_str(), req.runtime_mode.as_str()) {
        ("plan", _) => ("never", json!({"type": "readOnly"})),
        (_, "approval-required") => ("untrusted", json!({"type": "readOnly"})),
        (_, "auto-accept-edits") => ("on-request", json!({"type": "workspaceWrite"})),
        _ => ("never", json!({"type": "dangerFullAccess"})),
    }
}

pub fn turn_start(id: u64, thread: &str, req: &TurnRequest) -> String {
    turn_with_images(id,thread,req,&[])
}

pub fn turn_with_images(id: u64, thread: &str, req: &TurnRequest, images: &[String]) -> String {
    let (approval, sandbox) = policy(req);
    let mut input = text_input(&req.prompt);
    if let Some(parts) = input.as_array_mut() {
        parts.extend(images.iter().map(|url| json!({"type":"image","url":url})));
    }
    let mut params = json!({"threadId": thread, "input": input, "approvalPolicy": approval, "approvalsReviewer": "user", "sandboxPolicy": sandbox, "summary": "detailed"});
    if let Some(model) = &req.model {
        params["model"] = json!(model);
        if req.provider_events || req.interaction_mode == "plan" {
            params["collaborationMode"] = json!({
                "mode": if req.interaction_mode == "plan" { "plan" } else { "default" },
                "settings": {
                    "model": model,
                    "reasoning_effort": req.reasoning_effort,
                    "developer_instructions": null
                }
            });
        }
    }
    if let Some(effort) = &req.reasoning_effort {
        params["effort"] = json!(effort);
    }
    if let Some(fast) = req.fast_mode {
        params["serviceTier"] = json!(fast.then_some("fast"));
    }
    line(json!({"id": id, "method": "turn/start", "params": params}))
}

pub fn turn_steer(id: u64, thread: &str, expected_turn: &str, prompt: &str) -> String {
    line(json!({"id": id, "method": "turn/steer", "params": {"threadId": thread, "expectedTurnId": expected_turn, "input": text_input(prompt)}}))
}

pub fn turn_interrupt(id: u64, thread: &str, turn: &str) -> String {
    line(json!({"id": id, "method": "turn/interrupt", "params": {"threadId": thread, "turnId": turn}}))
}

/// What one line the server printed is.
#[derive(Debug, Clone, PartialEq)]
pub enum Inbound {
    /// The answer to a request of ours: the `result`, or the server's error message.
    Response { id: u64, outcome: Result<Value, String> },
    Notification { method: String, params: Value },
    /// A request of the server's that waits for our answer under its own `id` (a number or a string).
    Request { id: Value, method: String, params: Value },
    /// Not JSON, or JSON that is none of these.
    Other,
}

pub fn parse(text: &str) -> Inbound {
    let Ok(v) = serde_json::from_str::<Value>(text) else { return Inbound::Other };
    match (v.get("id"), v["method"].as_str()) {
        (Some(id), Some(method)) => Inbound::Request { id: id.clone(), method: method.to_string(), params: v["params"].clone() },
        (None, Some(method)) => Inbound::Notification { method: method.to_string(), params: v["params"].clone() },
        (Some(id), None) => {
            let Some(id) = id.as_u64() else { return Inbound::Other };
            let outcome = match v.get("error").filter(|e| !e.is_null()) {
                Some(error) => Err(error["message"].as_str().unwrap_or("the server refused the request").to_string()),
                None => Ok(v["result"].clone()),
            };
            Inbound::Response { id, outcome }
        }
        _ => Inbound::Other,
    }
}

/// What a request of the server's asks of the person.
#[derive(Debug, Clone, PartialEq)]
pub struct Ask {
    pub thread: String,
    /// What the person's answer names: the server's own `approvalId`, else the id of the item it is about.
    pub key: String,
    pub tool: String,
    pub args: Value,
    pub kind: AskKind,
}

#[derive(Debug, Clone, PartialEq)]
pub enum AskKind {
    Command,
    FileChange,
    /// The permissions the server asked for, echoed back when they are granted.
    Permissions(Value),
}

/// The ask a server request stands for; none for a request that is not an approval.
pub fn ask_of(method: &str, params: &Value) -> Option<Ask> {
    let thread = params["threadId"].as_str()?.to_string();
    let key = params["approvalId"].as_str().or_else(|| params["itemId"].as_str())?.to_string();
    let pick = |names: &[&str]| -> Value { names.iter().filter(|n| !params[**n].is_null()).map(|n| ((*n).to_string(), params[*n].clone())).collect::<serde_json::Map<_, _>>().into() };
    match method {
        "item/commandExecution/requestApproval" => Some(Ask { thread, key, tool: "command".into(), args: pick(&["command", "cwd", "reason"]), kind: AskKind::Command }),
        "item/fileChange/requestApproval" => Some(Ask { thread, key, tool: "file_change".into(), args: pick(&["reason", "grantRoot"]), kind: AskKind::FileChange }),
        "item/permissions/requestApproval" => Some(Ask { thread, key, tool: "permissions".into(), args: pick(&["reason", "permissions", "cwd"]), kind: AskKind::Permissions(params["permissions"].clone()) }),
        _ => None,
    }
}

/// The reply to the server's request `id` for the person's `verdict`.
pub fn answer(id: &Value, kind: &AskKind, verdict: Verdict) -> String {
    let result = match kind {
        AskKind::Command | AskKind::FileChange => json!({"decision": verdict.word()}),
        AskKind::Permissions(asked) => match verdict {
            Verdict::Accept => json!({"permissions": asked, "scope": "turn"}),
            Verdict::AcceptForSession => json!({"permissions": asked, "scope": "session"}),
            Verdict::Decline | Verdict::Cancel | Verdict::AcceptEditsForSession => json!({"permissions": {}, "scope": "turn"}),
        },
    };
    line(json!({"id": id, "result": result}))
}

/// The reply to a request of the server's that is no approval: an elicitation is declined, anything else is a method this client does not have.
pub fn questions(params: &Value) -> Option<Vec<Value>> {
    let source = params["questions"].as_array()?;
    let mut ids = HashSet::new();
    if source.is_empty() {
        return None;
    }
    source.iter().map(|question| {
        let id = question["id"].as_str().filter(|id| !id.is_empty())?;
        if !ids.insert(id) {
            return None;
        }
        let question_text = question["question"].as_str()?;
        let options: Vec<Value> = question["options"].as_array().into_iter().flatten().map(|option| {
            Some(json!({"label":option["label"].as_str()?,"description":option["description"].as_str().unwrap_or_default()}))
        }).collect::<Option<_>>()?;
        Some(json!({
            "id":id,"question":question_text,"header":question["header"].as_str().unwrap_or_default(),
            "options":options,"isOther":question["isOther"].as_bool().unwrap_or(false),
            "isSecret":question["isSecret"].as_bool().unwrap_or(false)
        }))
    }).collect()
}

pub fn answer_questions(id: &Value, questions: &[Value], answers: Option<Vec<String>>) -> String {
    let Some(answers) = answers else {
        return line(json!({"jsonrpc":"2.0","id":id,"error":{"code":0,"message":"User cancelled the question"}}));
    };
    let values: serde_json::Map<String, Value> = answers.into_iter().zip(questions)
        .filter_map(|(answer, question)| Some((question["id"].as_str()?.into(), json!({"answers":[answer]}))))
        .collect();
    line(json!({"id":id,"result":{"answers":values}}))
}

pub fn refuse(id: &Value, method: &str) -> String {
    if method == "mcpServer/elicitation/request" {
        return line(json!({"id": id, "result": {"action": "decline", "content": null, "_meta": null}}));
    }
    line(json!({"id": id, "error": {"code": -32601, "message": format!("Method not found: {method}")}}))
}

/// What a notification of a thread changes for the turn that runs on it.
#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    Event(ExecEvent),
    /// The server started the turn `id`.
    Started(String),
    /// The turn is over: `completed`, `interrupted` or `failed`.
    Ended(String),
}

/// Reads the notifications of one thread into neutral events, keeping what it needs of the item that is still open.
#[derive(Default)]
pub struct Translator {
    /// The items whose text arrived as deltas, so their completed text is not said again.
    streamed: HashSet<String>,
    spoke: bool,
    failed: bool,
    /// The tool calls of an item still open.
    open: HashSet<String>,
    plan_revision: u64,
}

fn text(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_string()
}

fn tool_name(item: &Value) -> String {
    match item["type"].as_str().unwrap_or_default() {
        "commandExecution" => "command".into(),
        "mcpToolCall" => format!("mcp__{}__{}", text(&item["server"]), text(&item["tool"])),
        "dynamicToolCall" => text(&item["tool"]),
        other => {
            let mut snake = String::new();
            for c in other.chars() {
                if c.is_ascii_uppercase() {
                    snake.push('_');
                }
                snake.push(c.to_ascii_lowercase());
            }
            snake
        }
    }
}

fn tool_input(item: &Value) -> Value {
    match item["type"].as_str().unwrap_or_default() {
        "commandExecution" => json!({"command": item["command"], "cwd": item["cwd"]}),
        "mcpToolCall" | "dynamicToolCall" => item["arguments"].clone(),
        _ => {
            let mut rest = item.clone();
            if let Some(map) = rest.as_object_mut() {
                for key in ["id", "type", "status"] {
                    map.remove(key);
                }
            }
            rest
        }
    }
}

fn tool_result(item: &Value) -> (String, bool) {
    let status = item["status"].as_str().unwrap_or("completed");
    match item["type"].as_str().unwrap_or_default() {
        "commandExecution" => (text(&item["aggregatedOutput"]), status == "completed" && item["exitCode"].as_i64().unwrap_or(0) == 0),
        "mcpToolCall" => {
            if let Some(error) = item["error"].as_object() {
                return (text(&error.get("message").cloned().unwrap_or_default()), false);
            }
            let result = &item["result"];
            let output = if result.is_null() { String::new() } else { result["content"].as_array().map_or_else(|| result.to_string(), |parts| parts.iter().filter_map(|p| p["text"].as_str()).collect::<Vec<_>>().join("\n")) };
            (output, status == "completed")
        }
        _ => (String::new(), status == "completed"),
    }
}

/// The items that are no tool: what the person said, what the model answered and thought, and the bookkeeping of the server.
fn is_tool(kind: &str) -> bool {
    !matches!(kind, "userMessage" | "agentMessage" | "reasoning" | "plan" | "fileChange" | "contextCompaction" | "enteredReviewMode" | "exitedReviewMode" | "hookPrompt" | "functionCallOutput" | "sleep")
}

impl Translator {
    /// A new turn begins on the thread.
    pub fn reset(&mut self) {
        *self = Translator::default();
    }

    pub fn provider_plan_events(&mut self, thread: &str, params: &Value) -> Option<[ExecEvent; 2]> {
        let turn = params["turnId"].as_str()?;
        let items: Vec<_> = params["plan"].as_array()?.iter().map(|step| {
            let completed = match step["status"].as_str()? {
                "completed" => true,
                "pending" | "inProgress" => false,
                _ => return None,
            };
            Some(json!({"text":step["step"].as_str()?,"completed":completed}))
        }).collect::<Option<_>>()?;
        self.plan_revision += 1;
        let item = json!({"type":"todo_list","id":format!("{turn}:plan:{}", self.plan_revision),"items":items});
        Some([
            provider_event_value(thread, json!({"type":"item.started","item":item})),
            provider_event_value(thread, json!({"type":"item.completed","item":item})),
        ])
    }

    /// The steps one notification of the thread stands for.
    pub fn notification(&mut self, method: &str, params: &Value) -> Vec<Step> {
        let item = &params["item"];
        let id = text(&item["id"]);
        match method {
            "turn/started" => vec![Step::Started(text(&params["turn"]["id"]))],
            "turn/completed" => {
                let turn = &params["turn"];
                let status = turn["status"].as_str().unwrap_or("completed").to_string();
                let mut steps = Vec::new();
                if status == "failed" && !self.failed {
                    let message = turn["error"]["message"].as_str().unwrap_or("the turn failed");
                    steps.push(Step::Event(ExecEvent::Error(message.to_string())));
                }
                steps.push(Step::Ended(status));
                steps
            }
            "error" if params["willRetry"] == false => {
                self.failed = true;
                vec![Step::Event(ExecEvent::Error(text(&params["error"]["message"])))]
            }
            "item/agentMessage/delta" => {
                let item_id = text(&params["itemId"]);
                let mut events = Vec::new();
                if self.streamed.insert(item_id) && self.spoke {
                    events.push(Step::Event(ExecEvent::Text("\n\n".into())));
                }
                self.spoke = true;
                events.push(Step::Event(ExecEvent::Text(text(&params["delta"]))));
                events
            }
            "item/reasoning/summaryTextDelta" => {
                self.streamed.insert(text(&params["itemId"]));
                vec![Step::Event(ExecEvent::Reasoning(text(&params["delta"])))]
            }
            "item/started" => match item["type"].as_str().unwrap_or_default() {
                kind if is_tool(kind) => {
                    self.open.insert(id.clone());
                    vec![Step::Event(ExecEvent::ToolStarted { id, name: tool_name(item), input: tool_input(item) })]
                }
                _ => Vec::new(),
            },
            "item/completed" => self.completed(item, id),
            _ => Vec::new(),
        }
    }

    fn completed(&mut self, item: &Value, id: String) -> Vec<Step> {
        let kind = item["type"].as_str().unwrap_or_default();
        let streamed = self.streamed.contains(&id);
        match kind {
            "agentMessage" if !streamed && !text(&item["text"]).is_empty() => {
                let mut steps = Vec::new();
                if self.spoke {
                    steps.push(Step::Event(ExecEvent::Text("\n\n".into())));
                }
                self.spoke = true;
                steps.push(Step::Event(ExecEvent::Text(text(&item["text"]))));
                steps
            }
            "reasoning" if !streamed => {
                let summary: Vec<&str> = item["summary"].as_array().map(|all| all.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
                if summary.is_empty() {
                    Vec::new()
                } else {
                    vec![Step::Event(ExecEvent::Reasoning(summary.join("\n\n")))]
                }
            }
            "plan" => vec![Step::Event(ExecEvent::Text(text(&item["text"])))],
            "fileChange" => {
                let ok = item["status"].as_str().unwrap_or("completed") == "completed";
                let changes = item["changes"].as_array().cloned().unwrap_or_default();
                changes
                    .iter()
                    .enumerate()
                    .flat_map(|(n, change)| {
                        let call = format!("{id}:{n}");
                        let name = match change["kind"]["type"].as_str() {
                            Some("add") => "create_file",
                            Some("delete") => "delete_file",
                            _ => "Edit",
                        };
                        [Step::Event(ExecEvent::ToolStarted { id: call.clone(), name: name.into(), input: json!({"path": change["path"], "diff": change["diff"]}) }), Step::Event(ExecEvent::ToolFinished { id: call, output: String::new(), ok })]
                    })
                    .collect()
            }
            kind if is_tool(kind) => {
                let (output, ok) = tool_result(item);
                let mut steps = Vec::new();
                if !self.open.remove(&id) {
                    steps.push(Step::Event(ExecEvent::ToolStarted { id: id.clone(), name: tool_name(item), input: tool_input(item) }));
                }
                steps.push(Step::Event(ExecEvent::ToolFinished { id, output, ok }));
                steps
            }
            _ => Vec::new(),
        }
    }
}

const TOKEN_FIELDS: [(&str, &str); 5] = [
    ("inputTokens", "input_tokens"),
    ("cachedInputTokens", "cached_input_tokens"),
    ("cacheWriteInputTokens", "cache_write_input_tokens"),
    ("outputTokens", "output_tokens"),
    ("reasoningOutputTokens", "reasoning_output_tokens"),
];

#[derive(Clone, Copy, Default)]
struct TokenCounts([u64; TOKEN_FIELDS.len()]);

impl TokenCounts {
    fn read(value: &Value) -> Self {
        Self(TOKEN_FIELDS.map(|(name, _)| value[name].as_u64().unwrap_or_default()))
    }
}

pub struct Completion {
    defaults: Value,
    total: Option<TokenCounts>,
    usage: TokenCounts,
    model: Option<String>,
    effort: Option<String>,
    terminal_error: Option<Value>,
}

impl Completion {
    pub fn new(profile: &Value, fresh: bool) -> Self {
        Self {
            defaults: json!({
                "model": profile["model"].as_str(),
                "modelProvider": profile["modelProvider"].as_str().or_else(|| profile["thread"]["modelProvider"].as_str()),
                "reasoningEffort": profile["reasoningEffort"].as_str(),
                "serviceTier": profile["serviceTier"].as_str(),
            }),
            total: fresh.then(TokenCounts::default),
            usage: TokenCounts::default(),
            model: None,
            effort: None,
            terminal_error: None,
        }
    }

    pub fn start(&mut self, request: &TurnRequest) {
        self.model.clone_from(&request.model);
        self.effort.clone_from(&request.reasoning_effort);
        if let Some(fast) = request.fast_mode {
            self.defaults["serviceTier"] = json!(fast.then_some("fast"));
        }
        self.usage = TokenCounts::default();
        self.terminal_error = None;
    }

    pub fn observe(&mut self, method: &str, params: &Value) {
        match method {
            "thread/tokenUsage/updated" => {
                let usage = &params["tokenUsage"];
                let mut delta = TokenCounts::read(&usage["last"]);
                if usage["total"].is_object() {
                    let total = TokenCounts::read(&usage["total"]);
                    // On resume the first total may already include earlier turns.
                    if let Some(previous) = self.total.replace(total) {
                        for (index, (&after, before)) in total.0.iter().zip(previous.0).enumerate() {
                            delta.0[index] = after.checked_sub(before).unwrap_or(delta.0[index]);
                        }
                    }
                }
                for (count, delta) in self.usage.0.iter_mut().zip(delta.0) {
                    *count = count.saturating_add(delta);
                }
            }
            "error" if params["willRetry"] == false && params["error"]["message"].is_string() => {
                self.terminal_error = Some(params["error"].clone());
            }
            "model/rerouted" => {
                if let Some(model) = params["toModel"].as_str() {
                    self.model = Some(model.to_owned());
                }
            }
            _ => {}
        }
    }

    pub fn failure(&mut self, thread_id: &str, error: &Value) -> Option<ExecEvent> {
        let early = self.terminal_error.take();
        let error = if error["message"].is_string() { error } else { early.as_ref()? };
        let mut payload = json!({"message":error["message"].as_str()?});
        if let Some(info) = error.get("codexErrorInfo").filter(|info| !info.is_null()) {
            payload["codexErrorInfo"] = info.clone();
        }
        Some(ExecEvent::ProviderCompletion(json!({"thread_id":thread_id,"error":payload})))
    }

    pub fn finish(&mut self, thread_id: &str) -> ExecEvent {
        if let Some(model) = self.model.take() {
            self.defaults["model"] = json!(model);
        }
        if let Some(effort) = self.effort.take() {
            self.defaults["reasoningEffort"] = json!(effort);
        }
        let usage: serde_json::Map<String, Value> = TOKEN_FIELDS.iter().zip(self.usage.0)
            .map(|((_, name), count)| ((*name).to_owned(), json!(count)))
            .collect();
        ExecEvent::ProviderCompletion(json!({
            "thread_id": thread_id, "settings": self.defaults, "usage": usage
        }))
    }
}

pub fn provider_session(thread_id: &str) -> ExecEvent {
    provider_event_value(thread_id, json!({"type":"thread.started","thread_id":thread_id}))
}

pub fn provider_event(thread_id: &str, method: &str, params: &Value) -> Option<ExecEvent> {
    let item = &params["item"];
    let event = match method {
        "turn/started" => json!({"type":"turn.started"}),
        "thread/tokenUsage/updated" if params["tokenUsage"]["last"].is_object() => {
            json!({"type":"thread.token_usage.updated","tokenUsage":params["tokenUsage"]})
        }
        "account/rateLimits/updated" if params["rateLimits"].is_object() => {
            json!({"type":"account.rate_limits.updated","rateLimits":params["rateLimits"]})
        }
        "thread/goal/cleared" => json!({"type":"thread.goal.cleared","threadId":thread_id}),
        "thread/goal/updated" if params["goal"].is_object() => {
            json!({"type":"thread.goal.updated","goal":params["goal"]})
        }
        "item/started" | "item/completed" if item["type"] == "plan" => {
            let event_type = if method == "item/started" { "item.started" } else { "item.completed" };
            json!({"type":event_type,"item":{"type":"plan","id":item["id"].as_str()?,"text":item["text"].as_str()?}})
        }
        "item/started" | "item/completed" if item["type"] == "agentMessage" => {
            let event_type = if method == "item/started" { "item.started" } else { "item.completed" };
            json!({
                "type": event_type, "item": {
                    "type":"agentMessage", "id":item["id"].as_str()?, "text":item["text"].as_str()?,
                    "phase":item["phase"].as_str(), "memoryCitation":item["memoryCitation"].as_str(),
                }
            })
        }
        _ => return None,
    };
    Some(provider_event_value(thread_id, event))
}

fn provider_event_value(thread_id: &str, event: Value) -> ExecEvent {
    ExecEvent::ProviderEvent { provider: "codex".into(), thread_id: thread_id.into(), event }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_ordered_codex_plan_updates_when_forwarded_then_each_snapshot_has_its_own_item_id() {
        let mut translator = Translator::default();
        let first = json!({"turnId":"turn","plan":[
            {"step":"Read fixture","status":"completed"},
            {"step":"Check output","status":"inProgress"}
        ]});
        let invalid = json!({"turnId":"turn","plan":[{"step":"Bad step","status":"unknown"}]});
        let mut final_plan = first.clone();
        final_plan["plan"][1]["status"] = json!("completed");
        let first_events = translator.provider_plan_events("thread", &first).unwrap();
        assert!(translator.provider_plan_events("thread", &invalid).is_none());
        let final_events = translator.provider_plan_events("thread", &final_plan).unwrap();
        for (events, revision, completed) in [(first_events, 1, false), (final_events, 2, true)] {
            let item = json!({"type":"todo_list","id":format!("turn:plan:{revision}"),"items":[
                {"text":"Read fixture","completed":true},{"text":"Check output","completed":completed}
            ]});
            assert_eq!(events, [
                provider_event_value("thread", json!({"type":"item.started","item":item})),
                provider_event_value("thread", json!({"type":"item.completed","item":item})),
            ]);
        }
    }

    #[test]
    fn given_codex_usage_updates_when_forwarded_then_the_context_window_and_quota_windows_survive() {
        let counts = json!({"totalTokens":1290,"inputTokens":1234,"cachedInputTokens":0,"outputTokens":56,"reasoningOutputTokens":0});
        let usage = json!({"total":counts,"last":counts,"modelContextWindow":10000});
        let limits = json!({"limitName":"Codex","primary":{"usedPercent":24,"windowDurationMins":300,"resetsAt":1700000000},"planType":"plus"});
        for (method, params, expected) in [
            ("thread/tokenUsage/updated", json!({"tokenUsage":usage}), json!({"type":"thread.token_usage.updated","tokenUsage":usage})),
            ("account/rateLimits/updated", json!({"rateLimits":limits}), json!({"type":"account.rate_limits.updated","rateLimits":limits})),
        ] {
            let Some(ExecEvent::ProviderEvent { provider, thread_id, event }) = provider_event("scripted-thread", method, &params) else {
                panic!("expected usage update for {method}");
            };
            assert_eq!(provider, "codex");
            assert_eq!(thread_id, "scripted-thread");
            assert_eq!(event, expected);
        }
    }

    #[test]
    fn given_a_resumed_thread_when_usage_updates_repeat_then_completion_counts_only_this_turn() {
        let mut completion = Completion::new(&json!({"model":"default"}), false);
        let request = req();
        completion.start(&request);
        let first = json!({"tokenUsage":{"total":{"inputTokens":110},"last":{"inputTokens":10}}});
        completion.observe("thread/tokenUsage/updated", &first);
        completion.observe("thread/tokenUsage/updated", &first);
        completion.observe("thread/tokenUsage/updated", &json!({
            "tokenUsage":{"total":{"inputTokens":117},"last":{"inputTokens":7}}
        }));
        completion.observe("model/rerouted", &json!({"toModel":"fallback"}));
        let ExecEvent::ProviderCompletion(first) = completion.finish("thread") else { panic!("expected completion") };
        assert_eq!(first["usage"]["input_tokens"], 17);
        assert_eq!(first["settings"]["model"], "fallback");

        completion.start(&request);
        completion.observe("thread/tokenUsage/updated", &json!({
            "tokenUsage":{"total":{"inputTokens":121},"last":{"inputTokens":4}}
        }));
        let ExecEvent::ProviderCompletion(second) = completion.finish("thread") else { panic!("expected completion") };
        assert_eq!(second["usage"]["input_tokens"], 4);
        assert_eq!(second["settings"]["model"], "gpt-x");
    }

    #[test]
    fn given_a_terminal_error_notice_when_completion_omits_it_then_the_error_is_retained_once() {
        let mut completion = Completion::new(&Value::Null, true);
        let error = json!({"message":"usage limit","codexErrorInfo":"usageLimitExceeded"});
        completion.observe("error", &json!({"willRetry":true,"error":error}));
        assert_eq!(completion.failure("thread", &Value::Null), None);
        completion.observe("error", &json!({"willRetry":false,"error":error}));
        assert_eq!(
            completion.failure("thread", &Value::Null),
            Some(ExecEvent::ProviderCompletion(json!({"thread_id":"thread","error":error}))),
        );
        completion.start(&req());
        assert_eq!(completion.failure("thread", &Value::Null), None);
    }

    fn req() -> TurnRequest {
        TurnRequest { thread_id: "t".into(), run_id: "r".into(), instance_id: "codex".into(), model: Some("gpt-x".into()), cwd: ".".into(), prompt: "go".into(), runtime_mode: "full-access".into(), interaction_mode: "default".into(), provider_events: false, goal_objective: None, resume_goal: false, goal_control: None, reasoning_effort: None, fast_mode: None, resume: None, tools: None }
    }

    fn feed(translator: &mut Translator, frames: &[Value]) -> Vec<Step> {
        frames.iter().flat_map(|f| translator.notification(f["method"].as_str().unwrap(), &f["params"])).collect()
    }

    fn ev(e: ExecEvent) -> Step {
        Step::Event(e)
    }

    #[test]
    fn given_the_runtime_modes_when_a_turn_is_started_then_each_runs_under_the_policy_of_its_mode_and_the_prompt_and_model_are_sent() {
        // Given one turn per mode of the thread
        let of = |runtime: &str, interaction: &str| serde_json::from_str::<Value>(&turn_start(7, "th", &TurnRequest { runtime_mode: runtime.into(), interaction_mode: interaction.into(), ..req() })).unwrap();
        // When each is built
        let (asks, edits, full, plan) = (of("approval-required", "default"), of("auto-accept-edits", "default"), of("full-access", "default"), of("full-access", "plan"));
        // Then the mode that asks has the CLI ask and only read, edits are accepted within the workspace, full access never asks, and a plan only reads
        let policy = |v: &Value| (v["params"]["approvalPolicy"].as_str().unwrap().to_string(), v["params"]["sandboxPolicy"]["type"].as_str().unwrap().to_string());
        assert_eq!(policy(&asks), ("untrusted".into(), "readOnly".into()));
        assert_eq!(policy(&edits), ("on-request".into(), "workspaceWrite".into()));
        assert_eq!(policy(&full), ("never".into(), "dangerFullAccess".into()));
        assert_eq!(policy(&plan), ("never".into(), "readOnly".into()));
        // And the request names its thread, its prompt as text input, the model and a reviewer that is the person
        assert_eq!((full["id"].clone(), full["method"].clone(), full["params"]["threadId"].clone(), full["params"]["model"].clone(), full["params"]["approvalsReviewer"].clone()), (json!(7), json!("turn/start"), json!("th"), json!("gpt-x"), json!("user")));
        assert_eq!(full["params"]["input"], json!([{"type": "text", "text": "go", "text_elements": []}]));
        assert!(serde_json::from_str::<Value>(&thread_start(1, None)).unwrap()["params"].get("model").is_none());
    }

    #[test]
    fn given_the_lines_a_server_prints_when_parsed_then_a_response_a_notification_and_a_request_of_its_own_are_told_apart() {
        // Given the answer to a request, an error, a notification, an approval request with a number id, one with a string id, and noise
        let ok = parse(r#"{"id":3,"result":{"turn":{"id":"u1"}}}"#);
        let bad = parse(r#"{"id":4,"error":{"code":-32600,"message":"invalid thread id: x"}}"#);
        let note = parse(r#"{"method":"turn/started","params":{"threadId":"th"},"emittedAtMs":1}"#);
        let asked = parse(r#"{"id":0,"method":"item/commandExecution/requestApproval","params":{"threadId":"th"}}"#);
        let named = parse(r#"{"id":"srv-1","method":"mcpServer/elicitation/request","params":{}}"#);
        // Then each is what it is, and a line that is no JSON, or has neither id nor method, is nothing
        assert_eq!(ok, Inbound::Response { id: 3, outcome: Ok(json!({"turn": {"id": "u1"}})) });
        assert_eq!(bad, Inbound::Response { id: 4, outcome: Err("invalid thread id: x".into()) });
        assert!(matches!(note, Inbound::Notification { method, .. } if method == "turn/started"));
        assert!(matches!(asked, Inbound::Request { id, .. } if id == json!(0)));
        assert!(matches!(named, Inbound::Request { id, .. } if id == json!("srv-1")));
        assert_eq!((parse("bye"), parse("{}")), (Inbound::Other, Inbound::Other));
    }

    #[test]
    fn given_an_approval_request_of_each_kind_when_the_person_answers_then_the_reply_has_the_shape_the_server_reads() {
        // Given the command approval of a recorded turn, a file change approval and a permission request
        let command = ask_of("item/commandExecution/requestApproval", &json!({"kind": "command", "threadId": "th", "turnId": "u", "itemId": "exec-1", "reason": "May I?", "command": "/bin/bash -lc \"touch a\"", "cwd": "/w"})).unwrap();
        let patch = ask_of("item/fileChange/requestApproval", &json!({"threadId": "th", "turnId": "u", "itemId": "fc-1", "reason": "edit", "grantRoot": "/w"})).unwrap();
        let sub = ask_of("item/commandExecution/requestApproval", &json!({"threadId": "th", "itemId": "exec-1", "approvalId": "ap-9", "command": "ls"})).unwrap();
        let permission = ask_of("item/permissions/requestApproval", &json!({"threadId": "th", "itemId": "p-1", "reason": "net", "permissions": {"network": {"enabled": true}, "fileSystem": null}})).unwrap();
        // Then the ask names its thread, a key (the approval id when there is one) and what the person is shown
        assert_eq!((command.thread.as_str(), command.key.as_str(), command.tool.as_str()), ("th", "exec-1", "command"));
        assert_eq!(command.args, json!({"command": "/bin/bash -lc \"touch a\"", "cwd": "/w", "reason": "May I?"}));
        assert_eq!((patch.key.as_str(), patch.tool.as_str(), sub.key.as_str()), ("fc-1", "file_change", "ap-9"));
        // And a command or file change is answered with a decision word, a permission with what was asked and its scope, or nothing when refused
        let read = |line: String| serde_json::from_str::<Value>(&line).unwrap();
        assert_eq!(read(answer(&json!(0), &command.kind, Verdict::Accept)), json!({"id": 0, "result": {"decision": "accept"}}));
        assert_eq!(read(answer(&json!("s"), &patch.kind, Verdict::AcceptForSession))["result"], json!({"decision": "acceptForSession"}));
        assert_eq!(read(answer(&json!(0), &command.kind, Verdict::Cancel))["result"], json!({"decision": "cancel"}));
        assert_eq!(read(answer(&json!(2), &permission.kind, Verdict::AcceptForSession))["result"], json!({"permissions": {"network": {"enabled": true}, "fileSystem": null}, "scope": "session"}));
        assert_eq!(read(answer(&json!(2), &permission.kind, Verdict::Decline))["result"], json!({"permissions": {}, "scope": "turn"}));
        // And a request that is no approval has none
        assert!(ask_of("item/tool/call", &json!({"threadId": "th", "itemId": "i"})).is_none());
    }

    #[test]
    fn given_two_codex_questions_when_answered_then_each_reply_uses_the_original_id() {
        let form = json!({"questions":[
            {"id":"first","question":"Which?", "isSecret":true},
            {"id":"second","question":"Confirm?", "options":[{"label":"Yes","description":"Confirm"}]}
        ]});
        let questions = questions(&form).unwrap();
        assert_eq!(questions[0]["isSecret"], true);
        assert_eq!(questions[1]["options"][0]["description"], "Confirm");
        let reply = answer_questions(&json!(14), &questions, Some(vec!["fixture".into(), "Yes".into()]));
        assert_eq!(serde_json::from_str::<Value>(&reply).unwrap(), json!({
            "id":14,"result":{"answers":{"first":{"answers":["fixture"]},"second":{"answers":["Yes"]}}}
        }));
    }

    #[test]
    fn given_requests_that_are_no_approval_when_refused_then_an_elicitation_is_declined_and_any_other_is_a_method_not_found() {
        let read = |line: String| serde_json::from_str::<Value>(&line).unwrap();
        assert_eq!(read(refuse(&json!("e1"), "mcpServer/elicitation/request")), json!({"id": "e1", "result": {"action": "decline", "content": null, "_meta": null}}));
        assert_eq!(read(refuse(&json!(5), "item/tool/call")), json!({"id": 5, "error": {"code": -32601, "message": "Method not found: item/tool/call"}}));
    }

    #[test]
    fn given_the_notifications_of_a_turn_with_a_command_when_translated_then_the_text_streams_the_tool_has_a_start_and_a_finish_and_the_turn_ends() {
        // Given the notifications of a recorded turn: a message that streams, a command that fails, a final answer that arrives only as its completed text, the end
        let frames = [
            json!({"method": "turn/started", "params": {"threadId": "th", "turn": {"id": "u1"}}}),
            json!({"method": "item/started", "params": {"item": {"type": "userMessage", "id": "m0"}}}),
            json!({"method": "item/started", "params": {"item": {"type": "agentMessage", "id": "m1", "text": ""}}}),
            json!({"method": "item/agentMessage/delta", "params": {"itemId": "m1", "delta": "I'll "}}),
            json!({"method": "item/agentMessage/delta", "params": {"itemId": "m1", "delta": "run it."}}),
            json!({"method": "item/completed", "params": {"item": {"type": "agentMessage", "id": "m1", "text": "I'll run it."}}}),
            json!({"method": "item/started", "params": {"item": {"type": "commandExecution", "id": "c1", "command": "/bin/bash -lc \"false\"", "cwd": "/w", "aggregatedOutput": null, "exitCode": null}}}),
            json!({"method": "item/commandExecution/outputDelta", "params": {"itemId": "c1", "delta": "x"}}),
            json!({"method": "item/completed", "params": {"item": {"type": "commandExecution", "id": "c1", "command": "/bin/bash -lc \"false\"", "status": "failed", "aggregatedOutput": "boom\n", "exitCode": 1}}}),
            json!({"method": "item/completed", "params": {"item": {"type": "agentMessage", "id": "m2", "text": "It failed."}}}),
            json!({"method": "thread/tokenUsage/updated", "params": {"threadId": "th"}}),
            json!({"method": "turn/completed", "params": {"threadId": "th", "turn": {"id": "u1", "status": "completed", "error": null}}}),
        ];
        // When they are translated
        let steps = feed(&mut Translator::default(), &frames);
        // Then the streamed text arrives as its deltas only, the command is one call that failed with its output, the second message follows after a break, and the turn ends completed
        assert_eq!(
            steps,
            vec![
                Step::Started("u1".into()),
                ev(ExecEvent::Text("I'll ".into())),
                ev(ExecEvent::Text("run it.".into())),
                ev(ExecEvent::ToolStarted { id: "c1".into(), name: "command".into(), input: json!({"command": "/bin/bash -lc \"false\"", "cwd": "/w"}) }),
                ev(ExecEvent::ToolFinished { id: "c1".into(), output: "boom\n".into(), ok: false }),
                ev(ExecEvent::Text("\n\n".into())),
                ev(ExecEvent::Text("It failed.".into())),
                Step::Ended("completed".into()),
            ]
        );
    }

    #[test]
    fn given_a_failed_turn_and_an_interrupted_one_when_translated_then_the_failure_is_one_error_and_an_interrupt_has_none() {
        // Given a final error notification followed by the turn's failed end, a failed end with no notification before it, and an interrupted end
        let mut translator = Translator::default();
        let error = json!({"method": "error", "params": {"error": {"message": "usage limit"}, "willRetry": false, "threadId": "th"}});
        let retried = json!({"method": "error", "params": {"error": {"message": "reconnecting"}, "willRetry": true, "threadId": "th"}});
        let failed = json!({"method": "turn/completed", "params": {"turn": {"id": "u", "status": "failed", "error": {"message": "usage limit"}}}});
        // When they are translated
        let with_notice = feed(&mut translator, &[retried, error, failed.clone()]);
        translator.reset();
        let without = feed(&mut translator, &[failed]);
        let interrupted = feed(&mut Translator::default(), &[json!({"method": "turn/completed", "params": {"turn": {"id": "u", "status": "interrupted", "error": null}}})]);
        // Then a retried error says nothing, the error is said once, and an interrupt ends the turn with no error
        assert_eq!(with_notice, vec![ev(ExecEvent::Error("usage limit".into())), Step::Ended("failed".into())]);
        assert_eq!(without, vec![ev(ExecEvent::Error("usage limit".into())), Step::Ended("failed".into())]);
        assert_eq!(interrupted, vec![Step::Ended("interrupted".into())]);
    }

    #[test]
    fn given_file_changes_and_an_mcp_call_when_translated_then_each_change_is_a_call_that_names_its_kind_and_the_mcp_call_names_its_server() {
        // Given a completed patch that adds one file and edits another, and an MCP tool call that answered with text
        let frames = [
            json!({"method": "item/completed", "params": {"item": {"type": "fileChange", "id": "f1", "status": "completed", "changes": [{"path": "a.txt", "kind": {"type": "add"}, "diff": "+x"}, {"path": "b.txt", "kind": {"type": "update"}, "diff": "-a+b"}]}}}),
            json!({"method": "item/started", "params": {"item": {"type": "mcpToolCall", "id": "k1", "server": "docs", "tool": "search", "arguments": {"q": "x"}}}}),
            json!({"method": "item/completed", "params": {"item": {"type": "mcpToolCall", "id": "k1", "server": "docs", "tool": "search", "status": "completed", "arguments": {"q": "x"}, "result": {"content": [{"type": "text", "text": "found"}]}, "error": null}}}),
        ];
        // When they are translated
        let steps = feed(&mut Translator::default(), &frames);
        // Then the patch is two calls (create_file and Edit, which the log turns into file changes), and the MCP call is `mcp__docs__search` with its text
        let names: Vec<(&str, &str)> = steps.iter().filter_map(|s| if let Step::Event(ExecEvent::ToolStarted { id, name, .. }) = s { Some((id.as_str(), name.as_str())) } else { None }).collect();
        assert_eq!(names, [("f1:0", "create_file"), ("f1:1", "Edit"), ("k1", "mcp__docs__search")]);
        assert_eq!(steps.last(), Some(&ev(ExecEvent::ToolFinished { id: "k1".into(), output: "found".into(), ok: true })));
        assert!(steps.contains(&ev(ExecEvent::ToolFinished { id: "f1:1".into(), output: String::new(), ok: true })));
    }
}
