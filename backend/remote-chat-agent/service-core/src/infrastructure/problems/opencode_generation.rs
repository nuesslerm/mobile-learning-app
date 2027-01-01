//! An answer written by opencode: one session per answer (or the one it corrects), its deltas read off the event stream.
use crate::application::ports::generation::measurement::Measurement;
use crate::application::ports::generation::{Binding, Generation, HeldSession, Task};
use crate::application::ports::opencode_client::Client;
use async_trait::async_trait;
use futures_util::StreamExt;
use rca_cli_driver::domain::{opencode as oc, ExecEvent};
use serde_json::{json, Value};
use std::sync::Arc;
use tokio::sync::{mpsc, OnceCell};

/// Whether a frame of a shared session belongs to the message `binding` sent.
fn accepts(binding: &Binding, frame: &Value) -> bool {
    let info = &frame["properties"]["info"];
    frame["type"] != "message.updated" || info["role"] != "assistant" || info["parentID"] == binding.message
}

fn variant(model: &str, backup_design: bool) -> Option<&'static str> {
    match model {
        "minimax/MiniMax-M3.1-Flash" | "minimax/DeepSeek-Flash" | "opencode-go/minimax-m3.1-flash" => Some("low"),
        "minimax/MiniMax-M3" | "opencode-go/minimax-m3" if backup_design => Some("none"),
        _ => None,
    }
}

struct Session(Client, String);

impl HeldSession for Session {
    fn id(&self) -> &str {
        &self.1
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        let client = self.0.clone();
        let id = self.1.clone();
        tokio::spawn(async move {
            for (method, tail) in [("POST", "/abort"), ("DELETE", "")] {
                if let Err(error) = client.request(method, &oc::session_path(&id, tail, ""), None).await {
                    tracing::warn!(event="reader.cleanup_failed", %error);
                }
            }
        });
    }
}

#[async_trait]
impl Generation for Client {
    async fn generate(&self, task: Task, model: &str, output: mpsc::Sender<String>) -> Result<(), String> {
        let attempt = task.attempt.clone();
        let mut metrics = attempt.begin(model);
        let result = self.stream_reader(task, model, output, &mut metrics).await;
        if result.is_err() {
            metrics.fail();
        }
        result
    }
}

impl Client {
    async fn stream_reader(
        &self,
        task: Task,
        model: &str,
        output: mpsc::Sender<String>,
        metrics: &mut Measurement<'_>,
    ) -> Result<(), String> {
        let mut events = self.open_stream("/event").await?;
        let local = OnceCell::new();
        let lease = task.steering.as_ref().map_or(&local, |s| s.session.as_ref());
        let session = lease
            .get_or_try_init(|| async {
                let created = self
                    .fetch_json(
                        "POST",
                        "/session",
                        Some(&json!({"title":"Reader","permission":[{"permission":"*","pattern":"*","action":"deny"}]})),
                    )
                    .await
                    .map_err(|e| e.to_string())?;
                let id = created["id"].as_str().ok_or("missing session")?;
                Ok::<_, String>(Arc::new(Session(self.clone(), id.into())) as Arc<dyn HeldSession>)
            })
            .await?;
        let id = session.id();
        let mut body = oc::prompt_body(&task.prompt, Some(model), false);
        body["tools"] = json!({"*":false});
        metrics.variant = variant(model, task.design && task.attempt.backup_solution());
        if let Some(effort) = metrics.variant {
            body["variant"] = json!(effort);
        }
        if let Some(binding) = &task.steering {
            body["messageID"] = json!(binding.message);
        }
        for source in task.sources {
            if let Some(url) = source.image {
                let mime = url
                    .split_once(';')
                    .and_then(|(s, _)| s.strip_prefix("data:"))
                    .ok_or("invalid image")?;
                let part =
                    json!({"type":"file","mime":mime,"filename":format!("{}.{}",source.id,mime.trim_start_matches("image/")),"url":url});
                body["parts"].as_array_mut().ok_or("missing parts")?.push(part);
            }
        }
        if let Some((id, sink)) = self.reader_recorder() {
            metrics.request_id = Some(id.clone());
            metrics.replay = Some(rca_cli_driver::infrastructure::replay::Replay::new(sink, id, body.clone()));
        }
        let reply = self
            .request("POST", &oc::session_path(id, "/prompt_async", ""), Some(&body))
            .await?;
        if !reply.ok() {
            return Err(format!("prompt refused: {}", reply.status));
        }
        metrics.accepted = true;
        let mut translator = oc::Translator::default();
        while let Some(frame) = events.next().await {
            let frame: Value = serde_json::from_str(&frame?).map_err(|e| e.to_string())?;
            if oc::session_of(&frame["properties"]) != Some(id) || task.steering.as_ref().is_some_and(|binding| !accepts(binding, &frame)) {
                continue;
            }
            let info = &frame["properties"]["info"];
            if frame["type"] == "message.updated" {
                metrics.usage(info);
                if info["error"].is_object() {
                    metrics.provider_error(&info["error"]);
                }
            } else if frame["type"] == "session.error" {
                metrics.provider_error(&frame["properties"]["error"]);
            }
            for step in translator.event(frame["type"].as_str().unwrap_or_default(), &frame["properties"]) {
                if let (Some(replay), oc::Step::Event(e)) = (&mut metrics.replay, &step) {
                    replay.event(e);
                }
                match step {
                    oc::Step::Event(ExecEvent::Reasoning(_)) => metrics.activity(),
                    oc::Step::Event(ExecEvent::Text(delta)) => {
                        metrics.delta(&delta);
                        output.send(delta).await.map_err(|_| "closed")?
                    }
                    oc::Step::Event(ExecEvent::Error(error)) => return Err(error),
                    oc::Step::Idle => {
                        metrics.finish();
                        return Ok(());
                    }
                    oc::Step::Asked { .. } => return Err("unexpected tool request".into()),
                    _ => {}
                }
            }
            if task.steering.is_some()
                && frame["type"] == "message.updated"
                && info["role"] == "assistant"
                && info["finish"] == "stop"
                && info["time"]["completed"].is_number()
                && info["error"].is_null()
            {
                metrics.finish();
                return Ok(());
            }
        }
        Err("provider disconnected".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::problems::steering::Steering;
    #[test]
    fn given_an_m3_backup_when_modeling_a_design_then_only_that_backup_skips_reasoning() {
        let m3 = "minimax/MiniMax-M3";
        assert_eq!(variant(m3, true), Some("none"));
        assert_eq!(variant(m3, false), None);
        assert_eq!(variant("minimax/MiniMax-M3.1-Flash", false), Some("low"));
        assert_eq!(variant("opencode-go/minimax-m3.1-flash", false), Some("low"));
        assert_eq!(variant("opencode-go/minimax-m3", true), Some("none"));
        assert_eq!(variant("opencode-go/minimax-m3", false), None);
        assert_eq!(variant("other/MiniMax-M3", true), None);
    }

    #[test]
    fn given_a_steer_when_the_previous_worker_finishes_then_only_the_matching_message_is_published() {
        let pool = Steering::default();
        let first = pool.bind("one", None, "msg_one".into());
        let second = pool.bind("two", Some("one"), "msg_two".into());
        let unrelated = pool.bind("other", None, "msg_other".into());
        assert!(Arc::ptr_eq(&first.session, &second.session));
        assert!(!Arc::ptr_eq(&first.session, &unrelated.session));
        let frame = json!({"type":"message.updated","properties":{"info":{"role":"assistant","parentID":"msg_one"}}});
        assert!(accepts(&first, &frame));
        assert!(!accepts(&second, &frame));
        drop(first);
        drop(second);
        let latest = pool.bind("three", Some("two"), "msg_three".into());
        assert_eq!(Arc::strong_count(&latest.session), 1);
        assert!(latest.session.get().is_none());
    }
}
