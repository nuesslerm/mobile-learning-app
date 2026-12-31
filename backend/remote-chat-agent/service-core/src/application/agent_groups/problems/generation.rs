use super::measurement::Attempt;
use crate::application::opencode_client::Client;
use crate::domain::problem::{desktop, useful, Source};
use async_trait::async_trait;
use futures_util::StreamExt;
use rca_cli_driver::domain::{opencode as oc, ExecEvent};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, Weak};
use tokio::sync::mpsc;
use tokio::sync::OnceCell;
use tokio::time::{Duration, Instant};
use tracing::Instrument;

#[derive(Clone)]
pub struct Task {
    pub(super) attempt: Attempt,
    pub prompt: String,
    pub(super) question: Option<String>,
    pub sources: Vec<Source>,
    pub(super) steering: Option<Binding>,
}

#[derive(Clone)]
pub(super) struct Binding {
    session: Arc<OnceCell<Session>>,
    message: String,
}

#[derive(Default)]
pub(super) struct Steering(Mutex<HashMap<String, Weak<OnceCell<Session>>>>);

impl Steering {
    pub fn bind(&self, id: &str, previous: Option<&str>, message: String) -> Binding {
        let mut active = self.0.lock().unwrap_or_else(|e| e.into_inner());
        active.retain(|_, session| session.strong_count() > 0);
        let session = previous
            .and_then(|id| active.get(id)?.upgrade())
            .unwrap_or_default();
        active.insert(id.to_owned(), Arc::downgrade(&session));
        Binding { session, message }
    }
}

impl Binding {
    fn accepts(&self, frame: &Value) -> bool {
        let info = &frame["properties"]["info"];
        frame["type"] != "message.updated"
            || info["role"] != "assistant"
            || info["parentID"] == self.message
    }
}

#[async_trait]
pub trait Generation: Send + Sync {
    async fn generate(
        &self,
        task: Task,
        model: &str,
        output: mpsc::Sender<String>,
    ) -> Result<(), String>;
}

struct Session(Client, String);
impl Drop for Session {
    fn drop(&mut self) {
        let client = self.0.clone();
        let id = self.1.clone();
        tokio::spawn(async move {
            for (method, tail) in [("POST", "/abort"), ("DELETE", "")] {
                if let Err(error) = client
                    .request(method, &oc::session_path(&id, tail, ""), None)
                    .await
                {
                    tracing::warn!(event="reader.cleanup_failed", %error);
                }
            }
        });
    }
}

#[async_trait]
impl Generation for Client {
    async fn generate(
        &self,
        task: Task,
        model: &str,
        output: mpsc::Sender<String>,
    ) -> Result<(), String> {
        let mut metrics = task.attempt.begin(model);
        let mut events = self.open_stream("/event").await?;
        let local = OnceCell::new();
        let lease = task
            .steering
            .as_ref()
            .map_or(&local, |s| s.session.as_ref());
        let session = lease.get_or_try_init(|| async {
            let created = self
                .fetch_json("POST", "/session", Some(&json!({"title":"Reader","permission":[{"permission":"*","pattern":"*","action":"deny"}]})))
                .await.map_err(|e| e.to_string())?;
            let id=created["id"].as_str().ok_or("missing session")?;
            Ok::<_,String>(Session(self.clone(),id.into()))
        }).await?;
        let id = session.1.as_str();
        let mut body = oc::prompt_body(&task.prompt, Some(model), false);
        body["tools"] = json!({"*":false});
        if matches!(
            model,
            "minimax/MiniMax-M3.1-Flash" | "minimax/DeepSeek-Flash"
        ) {
            body["variant"] = json!("low");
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
                let part = json!({"type":"file","mime":mime,"filename":format!("{}.{}",source.id,mime.trim_start_matches("image/")),"url":url});
                body["parts"]
                    .as_array_mut()
                    .ok_or("missing parts")?
                    .push(part);
            }
        }
        metrics.request_id = self.record_reader_request(&body);
        let reply = self
            .request(
                "POST",
                &oc::session_path(id, "/prompt_async", ""),
                Some(&body),
            )
            .await?;
        if !reply.ok() {
            return Err(format!("prompt refused: {}", reply.status));
        }
        metrics.accepted = true;
        let mut translator = oc::Translator::default();
        while let Some(frame) = events.next().await {
            let frame: Value = serde_json::from_str(&frame?).map_err(|e| e.to_string())?;
            if oc::session_of(&frame["properties"]) != Some(id)
                || task
                    .steering
                    .as_ref()
                    .is_some_and(|binding| !binding.accepts(&frame))
            {
                continue;
            }
            let info = &frame["properties"]["info"];
            if frame["type"] == "message.updated" {
                metrics.usage(info);
            }
            for step in translator.event(
                frame["type"].as_str().unwrap_or_default(),
                &frame["properties"],
            ) {
                match step {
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

fn response_body(raw: &str) -> Option<&str> {
    let raw = raw.trim_start();
    if let Some(question) = raw.strip_prefix("## Question") {
        return question.find("\n## ").map(|i| &question[i + 1..]);
    }
    (!"## Question".starts_with(raw)).then_some(raw)
}

pub struct Models {
    pub share_task: bool,
    pub now: fn() -> Instant,
    pub provider: Arc<dyn Generation>,
    pub primary: String,
    pub fallback: Option<String>,
}

impl Models {
    pub async fn race_optional(
        &self,
        task: Task,
        start: Instant,
        emit: impl FnMut(&str) -> Result<(), String>,
    ) -> Result<(), String> {
        let models = Self {
            share_task: self.share_task,
            provider: self.provider.clone(),
            primary: self.primary.clone(),
            fallback: None,
            now: self.now,
        };
        models.race(task, start, emit).await
    }

    #[tracing::instrument(name = "reader.generate", skip_all, fields(otel.kind = "internal"))]
    pub async fn race(
        &self,
        mut task: Task,
        start: Instant,
        mut emit: impl FnMut(&str) -> Result<(), String>,
    ) -> Result<(), String> {
        let remaining =
            Duration::from_secs(30).saturating_sub((self.now)().saturating_duration_since(start));
        if remaining.is_zero() {
            return Err("reader deadline".into());
        }
        if task
            .sources
            .iter()
            .any(|s| s.desktop.is_some() && s.image.is_some())
        {
            let previews = tokio::task::spawn_blocking(move || {
                for source in task.sources.iter_mut().filter(|s| s.desktop.is_some()) {
                    if let Some(png) = source.image.as_deref().and_then(desktop::preview) {
                        source.image = Some(png);
                    }
                }
                task.sources
            });
            task.sources = tokio::time::timeout(remaining, previews)
                .await
                .map_err(|_| "reader deadline")?
                .map_err(|e| e.to_string())?;
        }
        let question = task.question.as_deref().map(|question| {
            format!(
                "## Question\n{}\n",
                question.split_whitespace().collect::<Vec<_>>().join(" ")
            )
        });
        if let Some(prefix) = &question {
            emit(prefix)?;
        }
        let (tx, mut rx) = mpsc::channel(64);
        let mut workers = tokio::task::JoinSet::new();
        let launch = |model: String, attempt: usize| {
            let (provider, mut task, tx) = (self.provider.clone(), task.clone(), tx.clone());
            if attempt != 0 {
                task.steering = None;
            }
            let span = task.attempt.span(&model, attempt);
            async move {
                let (parts, mut stream) = mpsc::channel(32);
                let mut run = Box::pin(provider.generate(task, &model, parts));
                let done = loop {
                    tokio::select! {
                        result=&mut run =>break result,
                        Some(text)=stream.recv()=>if tx.send((attempt,Ok(Some(text)))).await.is_err(){return;},
                    }
                };
                while let Ok(text) = stream.try_recv() {
                    if tx.send((attempt, Ok(Some(text)))).await.is_err() {
                        return;
                    }
                }
                let _ = tx.send((attempt, done.map(|_| None))).await;
            }
            .instrument(span)
        };
        let primary = workers.spawn(launch(self.primary.clone(), 0));
        let mut alternate = None;
        let mut fallback = self.fallback.clone().filter(|m| m != &self.primary);
        let mut buffers = [String::new(), String::new()];
        let mut winner = None;
        let mut finished = [false, false];
        let elapsed = (self.now)().saturating_duration_since(start);
        let deadline = waits::pace_async(
            "reader hard deadline",
            Duration::from_secs(30).saturating_sub(elapsed),
        );
        let hedge = waits::pace_async(
            "reader alternate model threshold",
            Duration::from_secs(5).saturating_sub(elapsed),
        );
        tokio::pin!(deadline, hedge);
        loop {
            tokio::select! {
                biased;
                _=&mut deadline=>return Err("reader deadline".into()),
                _=&mut hedge, if winner.is_none() && fallback.is_some()=>{
                    if let Some(model)=fallback.take(){alternate=Some(workers.spawn(launch(model,1)));}
                }
                Some((attempt,event))=rx.recv()=>{
                    if winner.is_some_and(|w|w!=attempt){continue;}
                    match event {
                        Ok(Some(delta))=>{
                            let buffer=&mut buffers[attempt];
                            buffer.push_str(&delta);
                            if buffer.len()>128*1024{return Err("answer too long".into());}
                            if winner.is_none() && useful(buffer) {
                                winner=Some(attempt);
                                if attempt==1 {primary.abort();} else if let Some(other)=&alternate {other.abort();}
                            }
                            if attempt==0 || winner==Some(attempt) {
                                if let Some(prefix) = &question {
                                    if let Some(answer) = response_body(buffer) {
                                        emit(&format!("{prefix}{answer}"))?;
                                    }
                                } else {
                                    emit(buffer)?;
                                }
                            }
                        }
                        done=>{
                            finished[attempt]=true;
                            if winner==Some(attempt){return done.map(|_|());}
                            if let Some(model)=fallback.take_if(|_|attempt==0) {
                                alternate=Some(workers.spawn(launch(model,1)));
                            }
                            if finished[0] && (alternate.is_none() || finished[1]) {
                                return Err(done.err().unwrap_or_else(||"no usable answer".into()));
                            }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn given_a_steer_when_the_previous_worker_finishes_then_only_the_matching_message_is_published()
    {
        let pool = Steering::default();
        let first = pool.bind("one", None, "msg_one".into());
        let second = pool.bind("two", Some("one"), "msg_two".into());
        let unrelated = pool.bind("other", None, "msg_other".into());
        assert!(Arc::ptr_eq(&first.session, &second.session));
        assert!(!Arc::ptr_eq(&first.session, &unrelated.session));
        let frame = json!({"type":"message.updated","properties":{"info":{"role":"assistant","parentID":"msg_one"}}});
        assert!(first.accepts(&frame));
        assert!(!second.accepts(&frame));
        drop(first);
        drop(second);
        let latest = pool.bind("three", Some("two"), "msg_three".into());
        assert_eq!(Arc::strong_count(&latest.session), 1);
        assert!(latest.session.get().is_none());
    }
}
