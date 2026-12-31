//! What a client reads of threads. What the agent API knows (the family, the search, the shelf) is asked of it; what t3 keeps as a cache of
//! the thread's log (items, archived rows) is read from its rows.
use crate::application::core::Core;
use crate::application::failure::{QueryFailure, field};
use crate::application::ports::{AgentError, Op};
use serde_json::{Map, Value, json};
use std::convert::Infallible;
use t3_contracts::wire;
use t3_contracts::time::{iso, parse_iso};
use use_case::blocking::{Handler, Message};

/// The most rows of the shelf one request of the agent API asks for.
const SHELF_PAGE: u32 = 50;

const SEARCH_DEFAULT: u32 = 20;

/// 9999-12-31T23:59:59Z, the latest date the shelf can be asked below.
const LATEST_INSTANT_MS: u64 = 253_402_300_799_000;

/// The most bytes of a workflow script `orchestration.getWorkflowScript` returns.
const WORKFLOW_SCRIPT_CAP: u64 = 256 * 1024;

pub(crate) fn failed(e: AgentError) -> QueryFailure {
    QueryFailure::Error(wire::host_error(&e.message()))
}

/// `orchestration.getTurnItem`: the row the thread's log made, or null once it is gone (as it is for a thread that never was).
pub struct ReadTurnItem<'a>(pub &'a Value);

impl Message for ReadTurnItem<'_> {
    type Output = Value;
    type Error = QueryFailure;
}

impl Handler<ReadTurnItem<'_>> for Core {
    fn handle(&mut self, ReadTurnItem(payload): ReadTurnItem<'_>) -> Result<Value, QueryFailure> {
        let (thread, item) = (field(payload, "threadId")?.to_string(), field(payload, "itemId")?);
        if self.row(&thread).is_none() {
            return Ok(json!({"item": null}));
        }
        self.sync_thread(&thread);
        Ok(json!({"item": self.engine().read(|state| state.entities.get(&thread).and_then(|e| e.turn_items.iter().find(|i| i["id"] == item).map(crate::domain::state::turn_item_wire)))}))
    }
}

/// `orchestration.searchThreads`: the agent API's matches, with the project of each thread. A title match reads as a user match on the title.
pub struct SearchThreads<'a>(pub &'a Value);

impl Message for SearchThreads<'_> {
    type Output = Value;
    type Error = QueryFailure;
}

impl Handler<SearchThreads<'_>> for Core {
    fn handle(&mut self, SearchThreads(payload): SearchThreads<'_>) -> Result<Value, QueryFailure> {
        let query = field(payload, "query")?.trim();
        if query.chars().count() < 2 {
            return Err(QueryFailure::Defect("Expected a string at least 2 characters long".into()));
        }
        let limit = payload.get("limit").and_then(Value::as_u64).map_or(SEARCH_DEFAULT, |l| l.clamp(1, 50) as u32);
        let found = self.agent().run(&Op::ThreadSearch { query: query.to_string(), limit }).map_err(failed)?;
        let matches: Vec<Value> = found["matches"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|hit| {
                let thread = hit["thread"].as_str()?;
                let row = self.row(thread)?;
                let source = if hit["source"] == "assistant" { "assistant" } else { "user" };
                let snippet = hit["snippet"].as_str().or_else(|| hit["title"].as_str()).unwrap_or_default();
                let at = hit["at_ms"].as_i64().map_or(Value::Null, |ms| json!(iso(ms)));
                Some(json!({"threadId": thread, "projectId": row["projectId"], "source": source, "snippet": snippet.chars().take(240).collect::<String>(), "messageCreatedAt": at}))
            })
            .collect();
        Ok(json!({"matches": matches, "snapshotSequence": self.engine().read(|s| s.last_sequence)}))
    }
}

/// `orchestration.getThreadFamily`: the live threads of the thread's family, from the agent API's lineage, as t3's shell rows.
pub struct ReadFamily<'a>(pub &'a Value);

impl Message for ReadFamily<'_> {
    type Output = Value;
    type Error = QueryFailure;
}

impl Handler<ReadFamily<'_>> for Core {
    fn handle(&mut self, ReadFamily(payload): ReadFamily<'_>) -> Result<Value, QueryFailure> {
        let thread = field(payload, "threadId")?;
        let sequence = self.engine().read(|s| s.last_sequence);
        if self.row(thread).is_none() {
            return Ok(json!({"snapshotSequence": sequence, "threads": []}));
        }
        if let Some(agent_thread) = self.thread_for_agent(thread) {
            self.agent().ensure_thread(&agent_thread).map_err(failed)?;
        }
        let family = self.agent().run(&Op::ThreadFamily { thread: thread.to_string() }).map_err(failed)?;
        let rows: Vec<Value> = family["threads"].as_array().into_iter().flatten().filter_map(|t| t["thread"]["id"].as_str().and_then(|id| self.row(id))).map(Value::Object).collect();
        Ok(json!({"snapshotSequence": sequence, "threads": rows}))
    }
}

/// `orchestration.getThreadTitles`: the titles of the asked threads t3 holds, archived ones included; unknown ids are absent.
pub struct ReadThreadTitles<'a>(pub &'a Value);

impl Message for ReadThreadTitles<'_> {
    type Output = Value;
    type Error = QueryFailure;
}

impl Handler<ReadThreadTitles<'_>> for Core {
    fn handle(&mut self, ReadThreadTitles(payload): ReadThreadTitles<'_>) -> Result<Value, QueryFailure> {
        let titles: Map<String, Value> = Self::requested_ids(payload)?.into_iter().filter_map(|id| self.row(id).map(|row| (id.to_string(), row["title"].clone()))).collect();
        Ok(Value::Object(titles))
    }
}

/// `orchestration.getThreadLinkMetadata`: title and project of each asked thread t3 holds.
pub struct ReadThreadLinks<'a>(pub &'a Value);

impl Message for ReadThreadLinks<'_> {
    type Output = Value;
    type Error = QueryFailure;
}

impl Handler<ReadThreadLinks<'_>> for Core {
    fn handle(&mut self, ReadThreadLinks(payload): ReadThreadLinks<'_>) -> Result<Value, QueryFailure> {
        let meta: Map<String, Value> = Self::requested_ids(payload)?.into_iter().filter_map(|id| self.row(id).map(|row| (id.to_string(), json!({"title": row["title"], "projectId": row["projectId"]})))).collect();
        Ok(Value::Object(meta))
    }
}

/// `orchestration.getNativeChildWork`: the work of an Antigravity subagent's children. rca runs no provider-native subagents, so a thread t3
/// holds has none (the pinned server answers the same for any thread that is not one), and an unknown thread is the query's declared error.
pub struct ReadChildWork<'a>(pub &'a Value);

impl Message for ReadChildWork<'_> {
    type Output = Value;
    type Error = QueryFailure;
}

impl Handler<ReadChildWork<'_>> for Core {
    fn handle(&mut self, ReadChildWork(payload): ReadChildWork<'_>) -> Result<Value, QueryFailure> {
        let thread = field(payload, "threadId")?;
        if self.row(thread).is_none() {
            return Err(QueryFailure::Error(wire::thread_missing_error("OrchestrationV2GetNativeChildWorkError", thread, json!({"threadId": thread}))));
        }
        Ok(json!({"children": []}))
    }
}

/// `orchestration.subscribePromptSuggestion`: the predicted next prompt of a run, which rca does not predict, so the stream holds the one
/// frame the pinned server sends when there is none (null), for a thread t3 holds or not.
pub struct SuggestPrompt<'a>(pub &'a Value);

impl Message for SuggestPrompt<'_> {
    type Output = Vec<Value>;
    type Error = QueryFailure;
}

impl Handler<SuggestPrompt<'_>> for Core {
    fn handle(&mut self, SuggestPrompt(payload): SuggestPrompt<'_>) -> Result<Vec<Value>, QueryFailure> {
        field(payload, "threadId")?;
        Ok(vec![Value::Null])
    }
}

/// `orchestration.getOlderSettledThreads`: pages the agent API's settled shelf below the cursor until `limit` rows of the asked projects are
/// found, counting across pages; with `limit` 0 only the per-project counts.
pub struct ListOlderThreads<'a>(pub &'a Value);

impl Message for ListOlderThreads<'_> {
    type Output = Value;
    type Error = QueryFailure;
}

impl Handler<ListOlderThreads<'_>> for Core {
    fn handle(&mut self, ListOlderThreads(payload): ListOlderThreads<'_>) -> Result<Value, QueryFailure> {
        let before = payload.get("before").filter(|b| b.is_object()).ok_or_else(|| QueryFailure::Defect("Missing key\n  at [\"before\"]".into()))?;
        let settled = before["settledAt"].as_str().ok_or_else(|| QueryFailure::Defect("Expected a string at [\"before\"][\"settledAt\"]".into()))?;
        // The pin compares the text: what is no date sorts after every date when it starts above the digits, and before them otherwise
        let at = parse_iso(settled).and_then(|ms| u64::try_from(ms).ok()).unwrap_or(if settled > "9" { LATEST_INSTANT_MS } else { 0 });
        let limit = payload.get("limit").and_then(Value::as_u64).filter(|l| *l <= 50).ok_or_else(|| QueryFailure::Defect("Expected an integer between 0 and 50 at [\"limit\"]".into()))? as usize;
        let projects: Option<Vec<&str>> = payload.get("projectIds").and_then(Value::as_array).map(|p| p.iter().filter_map(Value::as_str).collect());
        let wanted = |row: &Map<String, Value>| projects.as_ref().is_none_or(|p| row["projectId"].as_str().is_some_and(|id| p.contains(&id)));
        let mut cursor = Some((at, before["threadId"].as_str().map(str::to_string)));
        let (mut rows, mut counts): (Vec<Value>, Vec<(String, u64)>) = (vec![], vec![]);
        while let Some(page_from) = cursor.take() {
            let page = self.agent().run(&Op::ThreadShelf { shelf: "settled", before: Some(page_from), limit: SHELF_PAGE }).map_err(failed)?;
            for entry in page["threads"].as_array().into_iter().flatten() {
                let Some(row) = entry["thread"]["id"].as_str().and_then(|id| self.row(id)).filter(&wanted) else { continue };
                if limit == 0 {
                    let project = row["projectId"].as_str().unwrap_or_default().to_string();
                    match counts.iter_mut().find(|(p, _)| *p == project) {
                        Some((_, n)) => *n += 1,
                        None => counts.push((project, 1)),
                    }
                } else if rows.len() < limit {
                    rows.push(Value::Object(row));
                }
            }
            let next = page["next"]["at_ms"].as_u64().map(|ms| (ms, page["next"]["thread"].as_str().map(str::to_string)));
            if limit == 0 || rows.len() < limit {
                cursor = next;
            }
        }
        let counts: Vec<Value> = counts.into_iter().map(|(project, count)| json!({"projectId": project, "count": count})).collect();
        Ok(json!({"snapshotSequence": self.engine().read(|s| s.last_sequence), "threads": rows, "counts": counts}))
    }
}

/// `orchestration.getArchivedShellSnapshot`: the archived threads and the projects they are in.
pub struct ListArchivedThreads;

impl Message for ListArchivedThreads {
    type Output = Value;
    type Error = Infallible;
}

impl Handler<ListArchivedThreads> for Core {
    fn handle(&mut self, ListArchivedThreads: ListArchivedThreads) -> Result<Value, Infallible> {
        Ok(self.engine().read(|state| {
            let snapshot = &state.shell_snapshot()["snapshot"];
            json!({"schemaVersion": snapshot["schemaVersion"], "snapshotSequence": snapshot["snapshotSequence"], "projects": snapshot["projects"], "threads": snapshot["archivedThreads"]})
        }))
    }
}

/// `orchestration.getWorkflowScript`: a script below the executor's `~/.claude/projects`, at most 256 KiB of it.
pub struct ReadWorkflowScript<'a>(pub &'a Value);

impl Message for ReadWorkflowScript<'_> {
    type Output = Value;
    type Error = QueryFailure;
}

impl Handler<ReadWorkflowScript<'_>> for Core {
    fn handle(&mut self, ReadWorkflowScript(payload): ReadWorkflowScript<'_>) -> Result<Value, QueryFailure> {
        let (asked, path) = (field(payload, "threadId")?, field(payload, "scriptPath")?);
        let refused = |reason: &str, message: &str| QueryFailure::Error(json!({"_tag": "OrchestrationGetWorkflowScriptError", "cause": {"message": message, "name": "OrchestrationWorkflowFileError"}, "reason": reason, "scriptPath": path}));
        if !(path.starts_with('/') && path.ends_with(".js")) {
            self.log("workflow.script.refused", &[("thread", asked.to_string()), ("reason", "invalid-path".to_string())]);
            return Err(refused("invalid-path", "Workflow files must be absolute paths with the expected extension."));
        }
        self.known_thread(payload)?;
        match self.agent().run(&Op::WorkflowScript { path: path.to_string(), length: WORKFLOW_SCRIPT_CAP }) {
            Ok(read) => {
                use base64::Engine;
                let bytes = base64::engine::general_purpose::STANDARD.decode(read["data"].as_str().unwrap_or_default()).unwrap_or_default();
                Ok(json!({"scriptPath": path, "contents": String::from_utf8_lossy(&bytes), "truncated": read["eof"] != json!(true)}))
            }
            Err(e) => {
                let (reason, message) = match &e {
                    AgentError::Refused { code, message } if code == "NOT_FOUND" && message.contains("root is unavailable") => ("root-unavailable", "Workflow file root unavailable."),
                    AgentError::Refused { code, .. } if code == "NOT_FOUND" => ("not-found", "Workflow file not found."),
                    AgentError::Refused { code, .. } if code == "PATH_OUTSIDE_ROOT" => ("outside-root", "Path is outside the workflow files root."),
                    AgentError::Refused { code, .. } if code == "NOT_A_FILE" => ("not-regular-file", "Workflow file is not a regular file."),
                    _ => ("read-failed", "Workflow file read failed."),
                };
                self.log("workflow.script.refused", &[("thread", asked.to_string()), ("reason", reason.to_string())]);
                Err(refused(reason, message))
            }
        }
    }
}

/// `orchestration.subscribeCommandOutput`: the frames of a command's output: the whole text as one replace, running only while the command is.
pub struct ReadCommandOutput<'a>(pub &'a Value);

impl Message for ReadCommandOutput<'_> {
    type Output = Vec<Value>;
    type Error = QueryFailure;
}

impl Handler<ReadCommandOutput<'_>> for Core {
    fn handle(&mut self, ReadCommandOutput(payload): ReadCommandOutput<'_>) -> Result<Vec<Value>, QueryFailure> {
        let (thread, item) = (field(payload, "threadId")?.to_string(), field(payload, "itemId")?);
        let no_command = || QueryFailure::Error(json!({"_tag": "OrchestrationV2CommandOutputError", "threadId": thread, "message": "No such command."}));
        if self.row(&thread).is_none() {
            return Err(no_command());
        }
        self.sync_thread(&thread);
        let found = self.engine().read(|state| state.entities.get(&thread).and_then(|e| e.turn_items.iter().find(|i| i["id"] == item && i["type"] == "command_execution").cloned()));
        let Some(found) = found else { return Err(no_command()) };
        let running = found["status"] == "running";
        Ok(vec![json!({"kind": "replace", "text": found["output"].as_str().unwrap_or_default(), "truncated": false, "running": running})])
    }
}

impl Core {
    pub(crate) fn row(&self, thread: &str) -> Option<Map<String, Value>> {
        self.engine().read(|state| state.threads.get(thread).cloned())
    }

    pub(crate) fn thread_is_held(&self, thread: &str) -> bool {
        self.row(thread).is_some()
    }

    fn known_thread(&self, payload: &Value) -> Result<String, QueryFailure> {
        let thread = field(payload, "threadId")?;
        self.row(thread).map(|_| thread.to_string()).ok_or_else(|| QueryFailure::Error(wire::not_found_error("thread", thread)))
    }

    /// The thread of `payload` as the RPC's own error `tag` names its absence, with `extra`'s fields beside the cause.
    pub(crate) fn thread_or_missing(&self, payload: &Value, tag: &str, extra: Value) -> Result<String, QueryFailure> {
        let thread = field(payload, "threadId")?;
        self.row(thread).map(|_| thread.to_string()).ok_or_else(|| QueryFailure::Error(wire::thread_missing_error(tag, thread, extra)))
    }

    /// The thread ids of `threadIds`, a decode defect for anything else.
    fn requested_ids(payload: &Value) -> Result<Vec<&str>, QueryFailure> {
        let ids = payload.get("threadIds").and_then(Value::as_array).ok_or_else(|| QueryFailure::Defect("Missing key\n  at [\"threadIds\"]".into()))?;
        ids.iter().map(|id| id.as_str().filter(|s| !s.is_empty()).ok_or_else(|| QueryFailure::Defect("Expected a non-empty string at [\"threadIds\"][*]".into()))).collect()
    }
}
