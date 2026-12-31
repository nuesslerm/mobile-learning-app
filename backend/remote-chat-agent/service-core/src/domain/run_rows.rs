//! The record of one-shot runs the app's runs list reads: one JSONL row when a run starts and one when it ends, in a file beside the run log.
//! A reader folds the rows by run id, newest first. The lines of a run (what `opencode run --format json` printed, in the shape the app parses)
//! arrive with its end row; a run that never wrote one (the service restarted) is shown finished after an hour.

use serde_json::{json, Map, Value};
use std::collections::HashMap;

const KEPT_RUNS: usize = 200;
const LISTED_RUNS: usize = 100;
const MAX_LINES: usize = 400;
const MAX_LINE_CHARS: usize = 4000;
const MAX_PROMPT_CHARS: usize = 2000;
const STALE_RUNNING_MS: i64 = 3_600_000;

/// What a run asked and who asked, written when it starts.
pub struct Started<'a> {
    pub run_id: &'a str,
    pub prompt: &'a str,
    pub agent: Option<&'a str>,
    pub caller: &'a str,
    pub claude_session_id: Option<&'a str>,
    pub started_ms: i64,
}

/// What a run came to, written when it ends.
pub struct Finished<'a> {
    pub started: Started<'a>,
    pub finished_ms: i64,
    pub ok: bool,
    pub model: Option<String>,
    pub tokens: Option<Value>,
    pub cost: Option<f64>,
    pub events: &'a [Value],
}

fn clip(text: &str, chars: usize) -> String {
    text.chars().take(chars).collect()
}

fn base(started: &Started<'_>) -> Map<String, Value> {
    let mut row = Map::new();
    row.insert("runId".into(), json!(started.run_id));
    row.insert("prompt".into(), json!(clip(started.prompt, MAX_PROMPT_CHARS)));
    row.insert("agent".into(), json!(started.agent));
    row.insert("caller".into(), json!(started.caller));
    row.insert("claudeSessionId".into(), json!(started.claude_session_id));
    row.insert("startedAt".into(), json!(rca_core::time::iso(started.started_ms)));
    row
}

/// The row of a run that starts.
pub fn started(started: &Started<'_>) -> Value {
    let mut row = base(started);
    row.insert("status".into(), json!("running"));
    row.insert("finishedAt".into(), Value::Null);
    row.insert("ok".into(), Value::Null);
    row.insert("tokens".into(), Value::Null);
    row.insert("cost".into(), Value::Null);
    row.insert("durationMs".into(), Value::Null);
    Value::Object(row)
}

/// The row of a run that ended.
pub fn finished(run: &Finished<'_>) -> Value {
    let mut row = base(&run.started);
    row.insert("status".into(), json!("finished"));
    row.insert("finishedAt".into(), json!(rca_core::time::iso(run.finished_ms)));
    row.insert("ok".into(), json!(run.ok));
    row.insert("model".into(), json!(run.model));
    row.insert("tokens".into(), run.tokens.clone().unwrap_or(Value::Null));
    row.insert("cost".into(), json!(run.cost));
    row.insert("durationMs".into(), json!((run.finished_ms - run.started.started_ms).max(0)));
    row.insert("lines".into(), json!(lines_of(run.events)));
    Value::Object(row)
}

/// An event of the turn as the app's run screen parses it: text and reasoning with their words, a tool call with its name, input and output, and a step
/// boundary. Anything else is left out.
fn line_of(event: &Value) -> Option<String> {
    let part = &event["part"];
    let line = match event["type"].as_str()? {
        kind @ ("text" | "reasoning") => json!({ "type": kind, "text": part["text"].as_str().unwrap_or_default() }),
        "tool_use" => {
            let mut line = json!({ "type": "tool_use", "name": part["tool"].as_str().unwrap_or("tool") });
            if !part["state"]["input"].is_null() {
                line["input"] = part["state"]["input"].clone();
            }
            if !part["state"]["output"].is_null() {
                line["output"] = part["state"]["output"].clone();
            }
            line
        }
        kind @ ("step_start" | "step_finish") => json!({ "type": kind }),
        _ => return None,
    };
    let text = line.to_string();
    Some(if text.chars().count() > MAX_LINE_CHARS { json!({ "type": "text", "text": clip(&text, MAX_LINE_CHARS) }).to_string() } else { text })
}

fn lines_of(events: &[Value]) -> Vec<String> {
    events.iter().filter_map(line_of).take(MAX_LINES).collect()
}

/// Rows as the lines of their file.
pub fn text_of(rows: &[Value]) -> String {
    rows.iter().map(|row| format!("{row}\n")).collect()
}

/// The rows of the file's text; a line that is no row is left out.
pub fn rows_of(text: &str) -> Vec<Value> {
    text.lines().filter_map(|l| serde_json::from_str(l).ok()).collect()
}

/// The newest row of each run, oldest run first by its start.
fn folded(rows: Vec<Value>) -> Vec<Value> {
    let mut by_run: HashMap<String, Value> = HashMap::new();
    let mut order: Vec<String> = Vec::new();
    for row in rows {
        let Some(id) = row["runId"].as_str().map(str::to_string) else { continue };
        if !by_run.contains_key(&id) {
            order.push(id.clone());
        }
        by_run.insert(id, row);
    }
    order.into_iter().filter_map(|id| by_run.remove(&id)).collect()
}

/// The newest `KEPT_RUNS` runs, once the file has grown a fifth past that; nothing before.
pub fn pruned(rows: Vec<Value>) -> Option<Vec<Value>> {
    let mut kept = folded(rows);
    if kept.len() <= KEPT_RUNS + KEPT_RUNS / 5 {
        return None;
    }
    Some(kept.split_off(kept.len() - KEPT_RUNS))
}

/// A run that began over an hour ago and never ended is shown finished, with no result.
fn settled(mut row: Value, now_ms: i64) -> Value {
    if row["status"] == "running" {
        let began = row["startedAt"].as_str().and_then(rca_core::time::parse).unwrap_or(now_ms);
        if now_ms - began > STALE_RUNNING_MS {
            row["status"] = json!("finished");
        }
    }
    row
}

fn meta(row: &Value) -> Value {
    let mut meta = row.clone();
    if let Some(object) = meta.as_object_mut() {
        object.remove("lines");
    }
    meta
}

/// The newest runs, newest first, filtered by `agent` and by `q` found in the prompt.
pub fn listed(rows: Vec<Value>, now_ms: i64, agent: Option<&str>, q: Option<&str>) -> Vec<Value> {
    let needle = q.map(str::to_lowercase);
    let mut runs: Vec<Value> = folded(rows)
        .into_iter()
        .map(|row| settled(row, now_ms))
        .filter(|row| agent.is_none_or(|a| row["agent"].as_str() == Some(a)))
        .filter(|row| needle.as_deref().is_none_or(|n| row["prompt"].as_str().is_some_and(|p| p.to_lowercase().contains(n))))
        .map(|row| meta(&row))
        .collect();
    runs.reverse();
    runs.truncate(LISTED_RUNS);
    runs
}

/// One run with its lines; a run that has not ended has none yet.
pub fn one(rows: Vec<Value>, now_ms: i64, run_id: &str) -> Option<Value> {
    let mut row = settled(folded(rows).into_iter().find(|r| r["runId"] == run_id)?, now_ms);
    if row.get("lines").is_none() {
        row["lines"] = json!([]);
    }
    Some(row)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_the_events_of_a_turn_when_read_as_lines_then_text_tools_and_steps_keep_their_shape_and_the_rest_is_dropped() {
        let events = [
            json!({ "type": "step_start", "part": {} }),
            json!({ "type": "reasoning", "part": { "text": "think" } }),
            json!({ "type": "tool_use", "part": { "tool": "bash", "state": { "input": { "command": "ls" }, "output": "a" } } }),
            json!({ "type": "text", "part": { "text": "done" } }),
            json!({ "type": "session.idle", "part": {} }),
        ];
        let lines: Vec<Value> = lines_of(&events).iter().map(|l| serde_json::from_str(l).unwrap()).collect();
        assert_eq!(lines, [json!({ "type": "step_start" }), json!({ "type": "reasoning", "text": "think" }), json!({ "type": "tool_use", "name": "bash", "input": { "command": "ls" }, "output": "a" }), json!({ "type": "text", "text": "done" })]);
    }
}
