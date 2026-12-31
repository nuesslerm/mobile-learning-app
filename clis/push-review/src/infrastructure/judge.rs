//! The model, behind the rca service that `wf test backends up` started for this job.
use agent_api_runs::AskParams;
use serde_json::{json, Value};
use std::path::Path;
use std::time::Duration;

const MINT: Duration = Duration::from_secs(30);

/// What each model of the ladder failed with: the last one alone is often only a missing credential.
fn why(run: &Value) -> String {
    let attempts = run["attempts"].as_array().into_iter().flatten();
    let reasons: Vec<String> = attempts.filter_map(|attempt| Some(format!("{}: {}", attempt["choice"]["model"].as_str()?, attempt["verdict"]["reason"].as_str()?))).collect();
    if reasons.is_empty() {
        return run["reason"].as_str().unwrap_or("no model answered").to_string();
    }
    reasons.join("; ")
}

pub struct Judge {
    url: String,
    bearer: String,
    deadline: Duration,
}

impl Judge {
    /// The service in `backends`, the file with what `wf test backends up` printed, opened with a bearer of its own.
    pub fn open(backends: &Path, deadline: Duration) -> Result<Judge, String> {
        let read = std::fs::read_to_string(backends).map_err(|error| format!("{}: {error}", backends.display()))?;
        let up: Value = serde_json::from_str(read.trim()).map_err(|error| format!("{}: {error}", backends.display()))?;
        let service = up["backends"].as_array().into_iter().flatten().find(|backend| backend["name"] == "rca-service").ok_or("no rca-service among the backends")?;
        let url = service["url"].as_str().ok_or("rca-service has no url")?;
        let secret = service["env"]["CHAT_AGENT_API_SECRET"].as_str().ok_or("rca-service names no CHAT_AGENT_API_SECRET")?;
        let minted = cli_http::Request::post(&format!("{url}/agent/v1/bearers")).header("x-bot-secret", secret).json(&json!({ "label": "ci-review" })).timeout(MINT).direct().send()?;
        let answer: Value = serde_json::from_str(&minted.text()).unwrap_or_default();
        let bearer = answer["token"].as_str().ok_or_else(|| format!("rca-service minted no bearer: HTTP {}", minted.status))?;
        Ok(Judge { url: url.replacen("http", "ws", 1), bearer: bearer.to_string(), deadline })
    }

    pub fn ask(&self, prompt: String) -> Result<String, String> {
        let params = AskParams {
            prompt,
            shape: Some("judge:text".to_string()),
            caller: Some("ci-review".to_string()),
            cwd: None,
            files: None,
            models: None,
            cli: None,
            session: None,
            agent: None,
            variant: None,
            title: None,
            auto: None,
            attach: None,
            command: None,
        };
        let options = model_call::Options { deadline: self.deadline, ..model_call::Options::default() };
        let run = model_call::ask(&self.url, &self.bearer, &params, &options).map_err(|failure| failure.to_string())?;
        if run["ok"] != true {
            return Err(why(&run));
        }
        Ok(run["output"]["text"].as_str().unwrap_or_default().to_string())
    }
}
