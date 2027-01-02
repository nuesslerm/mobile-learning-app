//! The doubles of everything the service reaches outside its process live in `remote-chat-agent-core`'s `testing` feature; the flow
//! tests name them here.

pub use remote_chat_agent_core::testing::{ev, fails, idle, says, CommandsPort, FakeCommands, FakeOpencode, FakeOutbound, OpencodePort, OutboundPort, Posted, Prompt, Run, Script};

use async_trait::async_trait;
use futures_util::StreamExt;
use model_sources::Prices;
use rca_ladder::subscription::{subscriptions, Subscription};
use rca_ladder::table::{Catalogue, Facts, ModelTable, Offers, Passed, Price, JOB_TYPES};
use rca_service_core::application::ports::models::{Freshness, ModelTables, Models};
use rca_service_core::application::ports::ActivityClock;
use rca_service_core::application::ports::thread_turns::{ThreadFailure, ThreadReply, ThreadTurns, Usage};
use remote_chat_agent_core::application::ports::Opencode;
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Duration;

/// A thread turn answered by the scripted opencode: a session is made, the prompt sent, and the text said until the session is idle. What a
/// test scripts with `on_prompt` is what the model "says"; the prompt it saw is in `find("POST", "*/prompt_async")`.
pub struct FakeThreads(pub Arc<FakeOpencode>);

#[async_trait]
impl ThreadTurns for FakeThreads {
    async fn turn(&self, _driver: &str, model: Option<&str>, prompt: &str) -> Result<ThreadReply, ThreadFailure> {
        let port = OpencodePort(self.0.clone());
        let failed = |message: String| ThreadFailure { timeout: false, message };
        let mut events = port.open_stream("/event").await.map_err(failed)?;
        let created = port.request("POST", "/session", None, Duration::from_secs(5)).await.map_err(failed)?;
        let id = serde_json::from_slice::<Value>(&created.body).ok().and_then(|v| v["id"].as_str().map(str::to_string)).ok_or_else(|| failed("no session id".into()))?;
        let mut body = json!({ "parts": [{ "type": "text", "text": prompt }] });
        if let Some((provider, model_id)) = model.and_then(|m| m.split_once('/')) {
            body["model"] = json!({ "providerID": provider, "modelID": model_id });
        }
        port.request("POST", &format!("/session/{id}/prompt_async"), Some(&body), Duration::from_secs(5)).await.map_err(failed)?;
        let mut text = String::new();
        let mut usage = None;
        let read = async {
            while let Some(data) = events.next().await {
                let event: Value = serde_json::from_str(&data.map_err(failed)?).unwrap_or(Value::Null);
                let props = &event["properties"];
                if props["sessionID"] != json!(id) {
                    continue;
                }
                match event["type"].as_str() {
                    Some("message.part.updated") if props["part"]["type"] == "text" => text = props["part"]["text"].as_str().unwrap_or_default().to_string(),
                    Some("message.updated") if props["info"]["tokens"].is_object() => {
                        let t = &props["info"]["tokens"];
                        usage = Some(Usage { input: t["input"].as_f64(), output: t["output"].as_f64(), reasoning: t["reasoning"].as_f64(), cache_read: t["cache"]["read"].as_f64(), cache_write: t["cache"]["write"].as_f64() });
                    }
                    Some("session.error") => return Err(failed(props["error"]["data"]["message"].as_str().unwrap_or("the session failed").to_string())),
                    Some("session.idle") => return Ok(()),
                    _ => {}
                }
            }
            Err(failed("the event stream ended".into()))
        };
        tokio::time::timeout(Duration::from_secs(10), read).await.map_err(|_| ThreadFailure { timeout: true, message: "no answer".into() })??;
        Ok(ThreadReply { text, thread: id, usage })
    }
}

/// Prices that do not change under a test.
pub struct FixedCatalogue;

impl Prices for FixedCatalogue {
    fn catalogue(&self, _held: &[Subscription]) -> Result<Catalogue, String> {
        let priced = |model: &str, input: f64| (model.to_string(), Facts { image: true, tools: true, context: 200_000, price: Some(Price { input, output: 4.0 * input, cache_read: None }) });
        Ok(Catalogue::from([
            priced("opencode-go/deepseek-v4.1-flash", 0.1),
            priced("minimax/MiniMax-M3", 0.3),
            priced("kimi-code-plan-global/kimi-for-coding", 0.6),
            priced("anthropic/claude-haiku-5-5", 1.0),
            priced("anthropic/claude-opus-5-6", 5.0),
        ]))
    }
}

/// A clock that stands still.
pub struct Midnight;

impl ActivityClock for Midnight {
    fn now_ms(&self) -> u64 {
        1_798_761_600_000
    }
}

/// The model table of two subscriptions whose models passed every entry test.
pub struct TwoSubscriptions;

impl ModelTables for TwoSubscriptions {
    fn models(&self, _: Freshness) -> Arc<Models> {
        let held = subscriptions();
        let offered = |subscription: &str, model: &str| (subscription.to_string(), BTreeSet::from([model.to_string()]));
        let offers = Offers::from([offered("opencode-go", "deepseek-v4.1-flash"), offered("kimi", "kimi-for-coding")]);
        let every_job = || JOB_TYPES.map(str::to_string).into();
        let passed = Passed::from([("opencode-go/deepseek-v4.1-flash".into(), every_job()), ("kimi-code-plan-global/kimi-for-coding".into(), every_job())]);
        let table = ModelTable::build(&held, &offers, &FixedCatalogue.catalogue(&held.subscriptions).expect("fixed prices"), &passed);
        Arc::new(Models { asked_at: 0, ladder_file: table.ladders(&held), rows: table.rows, misses: vec![] })
    }
}
