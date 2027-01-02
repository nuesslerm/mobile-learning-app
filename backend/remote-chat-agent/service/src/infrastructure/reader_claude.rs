//! Reader requests use the workspace subscription, independently of the general chat model ladder.
use super::exec_ports::AskExecutor;
use async_trait::async_trait;
use rca_cli_driver::{
    application::ports::{Link, Linker, ReplaySink},
    domain::{Driver, ExecEvent, TurnRequest},
    infrastructure::sessions::Sessions,
};
use rca_group_agent::host::{AtWorkspace, CliLauncher};
use rca_service_core::{
    application::ports::generation::{measurement::Measurement, Generation, Task},
    infrastructure::problems::Models,
};
use std::{path::Path, sync::Arc};
use tokio::sync::mpsc;

const MODEL: &str = "claude-opus-5-6";
const EFFORT: &str = "medium";

pub fn route(models: &Models) -> serde_json::Value {
    serde_json::json!({
        "model": models.primary,
        "effort": EFFORT,
        "provider": "Claude Code",
        "answerMode": "combined",
        "fallback": models.fallback,
        "deadlineSeconds": rca_service_core::application::problems::LIVE_DEADLINE.as_secs(),
    })
}

pub fn models(at: Arc<AskExecutor>) -> Models {
    Models {
        share_task: true,
        now: tokio::time::Instant::now,
        provider: Arc::new(Subscription(at)),
        primary: MODEL.into(),
        fallback: None,
    }
}

struct Subscription(Arc<AskExecutor>);

struct Capture {
    invocation: uuid::Uuid,
    host: Arc<dyn Linker>,
    images: Vec<String>,
}

#[async_trait]
impl Linker for Capture {
    fn invocation_id(&self) -> uuid::Uuid {
        self.invocation
    }

    fn images(&self) -> &[String] {
        &self.images
    }

    fn replay_sink(&self) -> Option<ReplaySink> {
        #[cfg(all(debug_assertions, unix))]
        if let Some(root) = std::env::var_os("RCA_PRIVATE_REPLAY_DIR") {
            let path = std::path::PathBuf::from(root);
            return path
                .is_absolute()
                .then(|| super::private_replay::sink(path));
        }
        None
    }

    async fn open(&self, driver: Driver, cwd: &Path, args: &[String]) -> Result<Link, String> {
        if driver != Driver::ClaudeAgent {
            return Err("unexpected Reader driver".into());
        }
        let mut flags = args.to_vec();
        flags.extend(["--tools".into(), String::new()]);
        let mut link = self.host.open(driver, cwd, &flags).await?;
        let send = link.send;
        let invocation = self.invocation;
        let images = self.images.len();
        link.send = Arc::new(move |line| {
            tracing::info!(event = "reader.executor_input", request_id = %invocation, line_bytes = line.len(), images);
            send(line)
        });
        Ok(link)
    }
}

struct Turn(Sessions);

impl Drop for Turn {
    fn drop(&mut self) {
        self.0.interrupt("reader");
        self.0.forget("reader");
    }
}

#[async_trait]
impl Generation for Subscription {
    async fn generate(
        &self,
        task: Task,
        model: &str,
        output: mpsc::Sender<String>,
    ) -> Result<(), String> {
        let attempt = task.attempt.clone();
        let mut metrics = attempt.begin(model);
        metrics.provider = "claude";
        metrics.variant = Some(EFFORT);
        let invocation = uuid::Uuid::new_v4();
        metrics.request_id = Some(invocation.to_string());
        metrics.report_progress();
        let result = match self.0.channel() {
            Ok(channel) => {
                let capture = Capture {
                    invocation,
                    host: AtWorkspace.linker(&channel),
                    images: task.sources.into_iter().filter_map(|s| s.image).collect(),
                };
                capture
                    .stream(self.0.workspace(), task.prompt, output, &mut metrics)
                    .await
            }
            Err(error) => Err(error),
        };
        if let Err(message) = &result {
            metrics.failure = Some(failure_kind(message));
            metrics.fail();
        }
        result
    }
}

// CLI errors may contain the entire request. Export only a known cause.
fn failure_kind(message: &str) -> &'static str {
    let lower = message.to_lowercase();
    for (needle, code) in [
        ("line of at most", "line_limit"), ("line is too long", "line_limit"),
        ("session_send failed", "input_rejected"), ("rate limit", "rate_limit"), ("usage limit", "usage_limit"), ("not logged in", "auth"),
        ("authentication", "auth"), ("unauthorized", "auth"), ("too large", "too_large"),
        ("too long", "too_large"), ("broken pipe", "pipe_closed"), ("killed by a signal", "signal"),
        ("timeout", "timeout"), ("did not answer in time", "timeout"), ("reader closed", "reader_closed"),
        ("interactive", "interactive"), ("process ended", "process_ended"), ("stream ended", "stream_ended"),
        ("executor", "executor"), ("disconnected", "disconnect"), ("connection", "connection"),
        ("overloaded", "overloaded"), ("invalid request", "invalid_request"),
    ] {
        if lower.contains(needle) { return code; }
    }
    "provider_error"
}

impl Capture {
    async fn stream(
        self,
        workspace: &str,
        prompt: String,
        output: mpsc::Sender<String>,
        metrics: &mut Measurement<'_>,
    ) -> Result<(), String> {
        let turn = Turn(Sessions::default());
        let req = TurnRequest {
            thread_id: "reader".into(),
            run_id: self.invocation.to_string(),
            instance_id: "claudeAgent".into(),
            model: Some(MODEL.into()),
            cwd: ".".into(),
            prompt,
            runtime_mode: "approval-required".into(),
            interaction_mode: "default".into(),
            provider_events: true,
            goal_objective: None,
            resume_goal: false,
            goal_control: None,
            reasoning_effort: Some(EFFORT.into()),
            fast_mode: None,
            resume: None,
            tools: None,
        };
        #[cfg(all(debug_assertions, unix))]
        let draft = super::private_replay::stream(self.invocation);
        let mut rx = turn.0.turn(workspace, Arc::new(self), req).await?;
        metrics.accepted = true;
        while let Some(event) = rx.recv().await {
            match event {
                ExecEvent::Text(delta) => {
                    metrics.delta(&delta);
                    #[cfg(all(debug_assertions, unix))]
                    if let Some(tx) = &draft {
                        tx.send_modify(|text| text.push_str(&delta));
                    }
                    output.send(delta).await.map_err(|_| "Reader closed")?;
                }
                ExecEvent::Reasoning(_) => metrics.activity(),
                ExecEvent::ProviderEvent { event, .. } if event["type"] == "result" => {
                    metrics.claude_usage(&event);
                }
                ExecEvent::ProviderEvent { event, .. } if event["type"] == "system" => {
                    tracing::info!(
                        event = "reader.provider_started",
                        actual_model = event["model"].as_str(),
                        request_id = metrics.request_id.as_deref()
                    );
                }
                ExecEvent::Done => {
                    metrics.finish();
                    return Ok(());
                }
                ExecEvent::Error(error) => return Err(error),
                ExecEvent::Approval { .. }
                | ExecEvent::ToolStarted { .. }
                | ExecEvent::Input { .. }
                | ExecEvent::InputForm { .. } => {
                    return Err("unexpected interactive Reader request".into())
                }
                _ => {}
            }
        }
        Err("Claude stream ended early".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rca_cli_driver::testing::{say, ScriptedLinker};
    use rca_service_core::{
        application::ports::generation::measurement::Attempt, domain::problem::Answer,
    };
    use serde_json::json;

    #[tokio::test]
    async fn given_a_hybrid_capture_when_opus_streams_then_text_and_image_travel_together_without_tools_or_a_backup(
    ) {
        let config = models(AskExecutor::new("mac".into()));
        assert_eq!(config.primary, "claude-opus-5-6");
        assert_eq!(route(&config), json!({
            "model": "claude-opus-5-6", "effort": "medium", "provider": "Claude Code",
            "answerMode": "combined", "fallback": null, "deadlineSeconds": 45
        }));
        assert!(config.fallback.is_none());
        let host = ScriptedLinker::reacting(|_, m| match m["type"].as_str() {
            Some("control_request") => vec![say(
                json!({"type":"control_response","response":{"subtype":"success","request_id":m["request_id"],"response":{"models":[]}}}),
            )],
            Some("user") => vec![
                say(
                    json!({"type":"stream_event","parent_tool_use_id":null,"event":{"type":"message_start","message":{"id":"m"}}}),
                ),
                say(
                    json!({"type":"stream_event","parent_tool_use_id":null,"event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"first"}}}),
                ),
                say(
                    json!({"type":"stream_event","parent_tool_use_id":null,"event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":" second"}}}),
                ),
                say(
                    json!({"type":"result","subtype":"success","is_error":false,"user_message_uuids":[m["uuid"]],"result":""}),
                ),
            ],
            _ => vec![],
        });
        let capture = Capture {
            invocation: uuid::Uuid::new_v4(),
            host: host.clone(),
            images: vec!["data:image/png;base64,QQ==".into()],
        };
        let now = tokio::time::Instant::now;
        let attempt = Attempt::new(&Answer::default(), false, now(), now);
        let (output, mut rx) = mpsc::channel(4);
        capture
            .stream("mac", "input".into(), output, &mut attempt.begin(MODEL))
            .await
            .unwrap();
        assert_eq!(rx.recv().await.as_deref(), Some("first"));
        assert_eq!(rx.recv().await.as_deref(), Some(" second"));
        let flags = host.flags();
        assert_eq!(flags.len(), 1);
        for pair in [
            ["--model", MODEL],
            ["--effort", "medium"],
            ["--tools", ""],
            ["--permission-mode", "default"],
        ] {
            assert!(flags[0].windows(2).any(|p| p == pair));
        }
        let (_, user) = host
            .received()
            .into_iter()
            .find(|(_, m)| m["type"] == "user")
            .unwrap();
        assert_eq!(user["message"]["content"][0]["text"], "input");
        assert_eq!(user["message"]["content"][1]["source"]["data"], "QQ==");
    }
}
