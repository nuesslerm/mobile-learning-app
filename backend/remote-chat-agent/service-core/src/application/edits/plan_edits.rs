//! The voice-edit planner: one question through the ladder that turns an instruction and the numbered code into edit alternatives. It
//! holds no session and names no agent or tool map, so any model and any agent CLI can answer; a malformed answer gets one more ask,
//! and an ask that is not answered in its time budget is a timeout.

use crate::application::ask::{Answer, AskFailure, AskModel};
use crate::application::ports::opencode_client::Client;
use crate::application::ports::thread_turns::Usage;
use crate::domain::settings::Settings;
use crate::domain::voice_dsl::{self as dsl, Alternative};
use regex::Regex;
use serde_json::Value;
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use use_case::{Handler, Message, UseCase};

/// The edits an instruction asks of the code, as alternatives to choose from.
pub struct PlanEdits {
    pub transcript: String,
    pub code: String,
    pub language: String,
}

impl Message for PlanEdits {
    type Output = Planned;
    type Error = PlanError;
}

#[derive(Debug)]
pub struct PlanError {
    pub code: &'static str,
    pub message: String,
}

impl PlanError {
    fn new(code: &'static str, message: String) -> Self {
        Self { code, message }
    }
}

#[derive(Debug)]
pub struct Meta {
    pub model: String,
    pub variant: String,
    pub usage: Option<Usage>,
    pub ms: u64,
    pub retried: bool,
}

pub struct Planned {
    pub transcript: String,
    pub alternatives: Vec<Alternative>,
    pub meta: Meta,
}

pub struct PlanEditsHandler {
    client: Client,
    ask: Arc<UseCase<AskModel>>,
}

fn prompt_variant(settings: &Settings) -> &'static str {
    if settings.voice_edit_prompt_v1 {
        "v1"
    } else {
        "v2"
    }
}

fn usage_of(value: Option<&Value>) -> Option<Usage> {
    let value = value?;
    let pick = |key: &str| value.get(key).and_then(Value::as_f64);
    Some(Usage { input: pick("input"), output: pick("output"), reasoning: pick("reasoning"), cache_read: pick("cacheRead"), cache_write: pick("cacheWrite") })
}

impl PlanEditsHandler {
    pub fn new(client: Client, ask: Arc<UseCase<AskModel>>) -> Self {
        Self { client, ask }
    }

    async fn turn(&self, prompt: &str, deadline: Duration) -> Result<Answer, AskFailure> {
        let question = AskModel { prompt: prompt.to_string(), files: Vec::new(), attach: Vec::new(), shape: "judge:text".into(), models: Vec::new(), caller: "voice-planner".into(), deadline };
        self.ask.run(question).await
    }
}

impl Handler<PlanEdits> for PlanEditsHandler {
    async fn handle(&self, PlanEdits { transcript, code, language }: PlanEdits) -> Result<Planned, PlanError> {
        let (transcript, code, language) = (transcript.as_str(), code.as_str(), language.as_str());
        let settings = self.client.env().settings();
        let variant = prompt_variant(&settings);
        let budget = Duration::from_millis(settings.voice_edit_turn_timeout_ms as u64);
        let budget_ms = budget.as_millis();
        // No agent carries the system text, so any model and any agent CLI reads it as the head of the prompt.
        let prompt = format!("{}\n\n{}", dsl::system_prompt(variant), dsl::user_prompt(variant, transcript, code, language));
        let started = self.client.now_ms();

        let mut answer = self.turn(&prompt, budget).await.map_err(|e| failed(e, budget_ms))?;
        let mut retried = false;
        let parsed = match parse_response(&answer.text, transcript) {
            Ok(parsed) => parsed,
            // Seen live: the model closed an alternative with one brace too many. A malformed answer is the model's slip, and one
            // more ask is cheaper than a re-recorded instruction.
            Err(e) if e.code == "parse_failed" => {
                answer = self.turn(&prompt, budget).await.map_err(|e| failed(e, budget_ms))?;
                retried = true;
                parse_response(&answer.text, transcript)?
            }
            Err(e) => return Err(e),
        };
        let alternatives = parsed.alternatives.iter().map(|a| dsl::complete_block_bodies(a, code, language)).collect();
        Ok(Planned {
            transcript: parsed.transcript,
            alternatives,
            meta: Meta { model: answer.model.clone().unwrap_or_default(), variant: variant.to_string(), usage: usage_of(answer.usage.as_ref()), ms: self.client.now_ms().saturating_sub(started), retried },
        })
    }
}

fn failed(failure: AskFailure, budget_ms: u128) -> PlanError {
    match failure {
        AskFailure::Timeout => PlanError::new("timeout", format!("Planner did not answer within {budget_ms}ms")),
        other => PlanError::new("llm_error", format!("LLM stream failed: {}", other)),
    }
}

fn fenced() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"```(?:json)?\s*([\s\S]*?)\s*```").unwrap_or_else(|e| panic!("bad pattern: {e}")))
}

/// The JSON of a reply: inside a fence when there is one, else from the first `{` to the last `}`, else the whole text.
fn json_text(text: &str) -> &str {
    if let Some(caps) = fenced().captures(text) {
        if let Some(m) = caps.get(1) {
            return m.as_str();
        }
    }
    match (text.find('{'), text.rfind('}')) {
        (Some(open), Some(close)) if close > open => &text[open..=close],
        _ => text,
    }
}

#[derive(Debug)]
struct Parsed {
    transcript: String,
    alternatives: Vec<Alternative>,
}

fn parse_response(text: &str, transcript: &str) -> Result<Parsed, PlanError> {
    let parsed = dsl::parse_lenient_json(json_text(text)).map(dsl::normalize_response).map_err(|message| PlanError::new("parse_failed", format!("Failed to parse LLM response as JSON: {message}\n\nRaw:\n{text}")))?;
    match dsl::parse_response(&parsed) {
        Ok(response) => {
            if response.alternatives.is_empty() {
                return Err(PlanError::new("no_alternatives", "LLM returned no alternatives".into()));
            }
            Ok(Parsed { transcript: response.transcript, alternatives: response.alternatives })
        }
        Err(message) => {
            // One malformed alternative must not sink the turn: keep every one that validates on its own, fail only when none does.
            let Some(items) = parsed.get("alternatives").and_then(Value::as_array).filter(|_| parsed.is_object()) else {
                return Err(PlanError::new("parse_failed", format!("Schema validation failed: {message}")));
            };
            let kept: Vec<Alternative> = items.iter().filter_map(|item| dsl::parse_alternative(item).ok()).collect();
            if kept.is_empty() {
                return Err(PlanError::new("parse_failed", format!("Schema validation failed for every alternative: {message}\n\nRaw:\n{text}")));
            }
            let own = parsed.get("transcript").and_then(Value::as_str).map(str::to_string);
            Ok(Parsed { transcript: own.unwrap_or_else(|| transcript.to_string()), alternatives: kept })
        }
    }
}
