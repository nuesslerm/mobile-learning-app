//! The `agent.runs` group: `runs.ask` hands one prompt to the ladder (`application::runs`), the same run `POST /runs` makes, for a client that holds a
//! device bearer. The run itself is a port, because it is blocking work that needs the service's client, ledgers and files.
use crate::application::runs;
use crate::domain::schema::Cli;
use agent_api_proto::{code, GroupName, Response};
use agent_api_runs::{self as api, AskParams, AskResult};
use async_trait::async_trait;
use base64::Engine;
use rca_agent_core::{Call, Group, Served};
use serde_json::Value;
use std::sync::Arc;

/// Runs one request down the ladder.
#[async_trait]
pub trait RunsPort: Send + Sync {
    async fn ask(&self, request: runs::Request) -> Result<Value, runs::Refused>;
}

const SERVED: [Served; 1] = [Served::service(api::RUNS_ASK, &[])];

pub struct RunsGroup {
    port: Arc<dyn RunsPort>,
}

impl RunsGroup {
    pub fn new(port: Arc<dyn RunsPort>) -> RunsGroup {
        RunsGroup { port }
    }
}

fn request_of(asked: AskParams) -> Result<runs::Request, String> {
    if let Some(cli) = asked.cli.as_deref() {
        if !Cli::ALL.contains(&cli) {
            return Err(format!("cli is one of {}", Cli::ALL.join(", ")));
        }
    }
    let mut files = Vec::new();
    for file in asked.files.unwrap_or_default() {
        let content = match (file.content, file.content_base64) {
            (Some(text), _) => text.into_bytes(),
            (None, Some(encoded)) => base64::engine::general_purpose::STANDARD.decode(encoded).map_err(|e| format!("file {:?}: content_base64 is not base64: {e}", file.path))?,
            (None, None) => unreachable!("AskParams::parse leaves a file one body"),
        };
        files.push(runs::AttachedFile { path: file.path, content });
    }
    Ok(runs::Request {
        prompt: asked.prompt,
        cwd: asked.cwd,
        files,
        shape: asked.shape,
        models: asked.models.unwrap_or_default(),
        cli: asked.cli,
        caller: asked.caller,
        session: asked.session,
        agent: asked.agent,
        variant: asked.variant,
        title: asked.title.filter(|t| !t.is_empty()),
        auto: asked.auto.unwrap_or(false),
        attach: asked.attach.unwrap_or_default(),
        command: asked.command,
    })
}

#[async_trait]
impl Group for RunsGroup {
    fn name(&self) -> GroupName {
        api::GROUP
    }

    fn methods(&self) -> &[Served] {
        &SERVED
    }

    async fn handle(&self, call: Call<'_>) -> Response {
        let id = call.id;
        let asked = match AskParams::parse(call.params) {
            Ok(asked) => asked,
            Err(e) => return e.response(id),
        };
        let request = match request_of(asked) {
            Ok(request) => request,
            Err(why) => return Response::error(id, code::INVALID_PARAMS, why),
        };
        match self.port.ask(request).await {
            Ok(run) => Response::result(id, serde_json::to_value(AskResult { run }).expect("a result serializes")),
            Err(runs::Refused::Invalid(why)) => Response::error(id, code::INVALID_PARAMS, why),
            Err(runs::Refused::Ledger(why)) => Response::error(id, api::code::LEDGER_UNAVAILABLE, why),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use agent_api_runs::testing::fixtures;
    use rca_agent_core::{AgentApi, Build};
    use serde_json::json;
    use std::sync::Mutex;

    /// Answers with a scripted result and remembers the request it was given.
    struct Scripted {
        answer: Mutex<Option<Result<Value, runs::Refused>>>,
        seen: Mutex<Vec<runs::Request>>,
    }

    #[async_trait]
    impl RunsPort for Scripted {
        async fn ask(&self, request: runs::Request) -> Result<Value, runs::Refused> {
            self.seen.lock().unwrap().push(request);
            self.answer.lock().unwrap().take().expect("the port was asked once")
        }
    }

    fn api_with(answer: Result<Value, runs::Refused>) -> (AgentApi, Arc<Scripted>) {
        let port = Arc::new(Scripted { answer: Mutex::new(Some(answer)), seen: Mutex::default() });
        (AgentApi::new(vec![Arc::new(RunsGroup::new(port.clone())) as Arc<dyn Group>]).unwrap(), port)
    }

    async fn send(api: &AgentApi, frame: &Value) -> Value {
        api.dispatch_text(Build { version: "v", commit: "c" }, &frame.to_string()).await
    }

    #[tokio::test]
    async fn given_the_recorded_exchanges_when_each_is_sent_then_the_group_answers_as_recorded() {
        for exchange in fixtures().into_iter().flat_map(|f| f.exchanges) {
            // Given the port the exchange needs: the run it reports, or the refusal it ends in
            let answer = if exchange.succeeds() {
                Ok(exchange.response["result"]["run"].clone())
            } else if exchange.response["error"]["code"] == json!("LEDGER_UNAVAILABLE") {
                Err(runs::Refused::Ledger(exchange.response["error"]["message"].as_str().unwrap().to_string()))
            } else {
                Err(runs::Refused::Invalid("never asked".into()))
            };
            let (api, port) = api_with(answer);
            // When the request is sent
            let answered = send(&api, &exchange.request).await;
            // Then the answer is the recorded one, and the port was asked only for requests that parse
            assert_eq!(answered, exchange.response, "{}", exchange.name);
            let asked_port = !port.seen.lock().unwrap().is_empty();
            assert_eq!(asked_port, exchange.succeeds() || exchange.response["error"]["code"] == json!("LEDGER_UNAVAILABLE"), "{}", exchange.name);
        }
    }

    #[tokio::test]
    async fn given_a_request_with_every_field_when_asked_then_the_port_gets_the_same_run_request_post_runs_builds() {
        // Given a request naming every field
        let (api, port) = api_with(Ok(json!({"text": "ok"})));
        let frame = json!({"id": 7, "method": "runs.ask", "params": {
            "prompt": "p", "cwd": "/w", "files": [{"path": "a.txt", "content": "hi"}, {"path": "b.bin", "content_base64": "YQ=="}], "shape": "judge:text", "models": ["m1"],
            "cli": "opencode", "caller": "ci", "session": "s", "agent": "a", "variant": "v", "title": "t", "auto": true, "attach": ["a.txt"], "command": "c"}});
        // When it is sent
        let answered = send(&api, &frame).await;
        // Then the run comes back whole and the port got every field, the binary file decoded
        assert_eq!(answered, json!({"id": 7, "result": {"run": {"text": "ok"}}}));
        let seen = port.seen.lock().unwrap();
        let r = &seen[0];
        assert_eq!((r.prompt.as_str(), r.cwd.as_deref(), r.shape.as_deref(), r.models.clone(), r.cli.as_deref(), r.caller.as_deref()), ("p", Some("/w"), Some("judge:text"), vec!["m1".to_string()], Some("opencode"), Some("ci")));
        assert_eq!((r.session.as_deref(), r.agent.as_deref(), r.variant.as_deref(), r.title.as_deref(), r.auto, r.attach.clone(), r.command.as_deref()), (Some("s"), Some("a"), Some("v"), Some("t"), true, vec!["a.txt".to_string()], Some("c")));
        assert_eq!(r.files.iter().map(|f| (f.path.as_str(), f.content.clone())).collect::<Vec<_>>(), vec![("a.txt", b"hi".to_vec()), ("b.bin", b"a".to_vec())]);
    }

    #[tokio::test]
    async fn given_a_cli_the_service_does_not_serve_when_asked_then_it_is_refused_before_the_port_runs() {
        let (api, port) = api_with(Ok(json!({})));
        let answered = send(&api, &json!({"id": 1, "method": "runs.ask", "params": {"prompt": "p", "cli": "emacs"}})).await;
        assert_eq!(answered["error"]["code"], json!("INVALID_PARAMS"));
        assert!(port.seen.lock().unwrap().is_empty());
    }
}
