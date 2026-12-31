//! One question to a model through the ladder: what the voice planner and the Tamil check ask. It names a shape and a deadline, never an
//! opencode agent, tool map or held session, so any model and any agent CLI the ladder reaches can answer.

use serde_json::Value;
use std::sync::Arc;
use std::time::Duration;
use super::ports::runs::{AttachedFile, Refused, Request};
use super::runs::run_once::RunOnce;
use use_case::{Handler, Message, UseCase};

/// One question to a model through the ladder.
pub struct AskModel {
    pub prompt: String,
    pub files: Vec<AttachedFile>,
    /// Staged paths the prompt carries as file parts, so a model that sees reads them without a tool call.
    pub attach: Vec<String>,
    pub shape: String,
    pub models: Vec<String>,
    pub caller: String,
    pub deadline: Duration,
}

#[derive(Debug)]
pub struct Answer {
    pub text: String,
    pub model: Option<String>,
    pub usage: Option<Value>,
    pub attempts: usize,
}

#[derive(Debug)]
pub enum AskFailure {
    /// The deadline passed before the ladder answered.
    Timeout,
    /// The request could not start (staging, the cooldown ledger).
    Refused(String),
    /// Every rung failed, or the one that answered said nothing.
    Failed(String),
}

impl std::fmt::Display for AskFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Timeout => write!(f, "no answer within the deadline"),
            Self::Refused(why) | Self::Failed(why) => write!(f, "{why}"),
        }
    }
}

impl Message for AskModel {
    type Output = Answer;
    type Error = AskFailure;
}

pub struct AskModelHandler {
    run: Arc<UseCase<RunOnce>>,
}

impl AskModelHandler {
    pub fn new(run: Arc<UseCase<RunOnce>>) -> Self {
        Self { run }
    }
}

impl Handler<AskModel> for AskModelHandler {
    async fn handle(&self, asked: AskModel) -> Result<Answer, AskFailure> {
        let request = Request { prompt: asked.prompt, files: asked.files, attach: asked.attach, shape: Some(asked.shape), models: asked.models, caller: Some(asked.caller), ..Request::default() };
        let result = tokio::time::timeout(asked.deadline, self.run.run(RunOnce(request))).await.map_err(|_| AskFailure::Timeout)?.map_err(|refused| match refused {
            Refused::Invalid(why) | Refused::Ledger(why) => AskFailure::Refused(why),
            Refused::Stopped(why) => AskFailure::Failed(why),
        })?;
        answer(&result)
    }
}

fn answer(result: &Value) -> Result<Answer, AskFailure> {
    let attempts = result["attempts"].as_array().map_or(0, Vec::len);
    if result["ok"] != Value::Bool(true) {
        let last = result["lastOutput"]["error"]["message"].as_str().unwrap_or("every model on the ladder failed");
        return Err(AskFailure::Failed(last.to_string()));
    }
    let text = result["output"]["text"].as_str().unwrap_or_default().trim().to_string();
    if text.is_empty() {
        return Err(AskFailure::Failed("the model returned no text".into()));
    }
    let model = result["attempt"]["choice"]["model"].as_str().map(str::to_string);
    Ok(Answer { text, model, usage: result.get("usage").cloned(), attempts })
}
