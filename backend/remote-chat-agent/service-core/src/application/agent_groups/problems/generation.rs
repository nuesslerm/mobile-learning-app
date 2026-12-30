use crate::application::opencode_client::Client;
use crate::domain::problem::{useful, Source};
use async_trait::async_trait;
use futures_util::StreamExt;
use rca_cli_driver::domain::{opencode as oc, ExecEvent};
use serde_json::{json, Value};
use std::sync::Arc;
use tokio::sync::mpsc;
use tokio::time::{Duration, Instant};

#[derive(Clone)]
pub struct Task {
    pub prompt: String,
    pub sources: Vec<Source>,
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
        let mut events = self.open_stream("/event").await?;
        let created = self
            .fetch_json(
                "POST",
                "/session",
                Some(&json!({"permission":[{"permission":"*","pattern":"*","action":"deny"}]})),
            )
            .await
            .map_err(|e| e.to_string())?;
        let id = created["id"].as_str().ok_or("missing session")?;
        let _session = Session(self.clone(), id.into());
        let mut body = oc::prompt_body(&task.prompt, Some(model), false);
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
        let mut translator = oc::Translator::default();
        while let Some(frame) = events.next().await {
            let frame: Value = serde_json::from_str(&frame?).map_err(|e| e.to_string())?;
            if oc::session_of(&frame["properties"]) != Some(id) {
                continue;
            }
            for step in translator.event(
                frame["type"].as_str().unwrap_or_default(),
                &frame["properties"],
            ) {
                match step {
                    oc::Step::Event(ExecEvent::Text(delta)) => {
                        output.send(delta).await.map_err(|_| "closed")?
                    }
                    oc::Step::Event(ExecEvent::Error(error)) => return Err(error),
                    oc::Step::Idle => return Ok(()),
                    oc::Step::Asked { .. } => return Err("unexpected tool request".into()),
                    _ => {}
                }
            }
        }
        Err("provider disconnected".into())
    }
}

pub struct Models {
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
            provider: self.provider.clone(),
            primary: self.primary.clone(),
            fallback: None,
            now: self.now,
        };
        models.race(task, start, emit).await
    }

    pub async fn race(
        &self,
        task: Task,
        start: Instant,
        mut emit: impl FnMut(&str) -> Result<(), String>,
    ) -> Result<(), String> {
        if (self.now)().saturating_duration_since(start) >= Duration::from_secs(30) {
            return Err("reader deadline".into());
        }
        let (tx, mut rx) = mpsc::channel(64);
        let mut workers = tokio::task::JoinSet::new();
        let launch = |model: String, attempt: usize| {
            let (provider, task, tx) = (self.provider.clone(), task.clone(), tx.clone());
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
                            if attempt==0 || winner==Some(attempt) {emit(buffer)?;}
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
