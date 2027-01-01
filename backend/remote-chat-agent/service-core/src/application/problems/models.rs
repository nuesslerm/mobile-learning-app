//! The models that write an answer: the first that says something useful is the answer, the alternate starts when the primary is slow.
use crate::application::ports::generation::{Generation, Task};
use crate::domain::problem::{desktop, parts, useful};
use std::sync::Arc;
use tokio::sync::{mpsc, oneshot};
use tokio::time::{Duration, Instant};
use tracing::Instrument;

fn response_body(raw: &str) -> Option<&str> {
    let raw = raw.trim_start();
    if let Some(question) = raw.strip_prefix("## Question") {
        return question.find("\n## ").map(|i| &question[i + 1..]);
    }
    (!"## Question".starts_with(raw)).then_some(raw)
}

pub(super) enum Response {
    Stream,
    Revision {
        ready: oneshot::Receiver<()>,
        summary: Option<String>,
    },
    Classification {
        allow_repeat: bool,
    },
}

fn route_label(text: &str, allow_repeat: bool) -> Option<&str> {
    let mut lines = text.lines().map(str::trim).filter(|line| !line.is_empty());
    let first = lines.next()?;
    let label = if first == "## Answer" { lines.next()? } else { first };
    if lines.next().is_some() {
        return None;
    }
    let label = label.strip_suffix('.').unwrap_or(label);
    let label = label.strip_prefix("**").and_then(|s| s.strip_suffix("**")).unwrap_or(label);
    match label {
        "REQUEST" | "EVIDENCE" => Some(label),
        "REPEAT" if allow_repeat => Some(label),
        _ => None,
    }
}

pub struct Models {
    pub share_task: bool,
    pub now: fn() -> Instant,
    pub provider: Arc<dyn Generation>,
    pub primary: String,
    pub fallback: Option<String>,
}

impl Models {
    pub(super) fn experiment(&self) -> bool {
        #[cfg(feature = "testing")]
        { self.provider.experiment() }
        #[cfg(not(feature = "testing"))]
        { false }
    }

    pub(crate) async fn race_optional(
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

    pub(crate) async fn race(
        &self,
        task: Task,
        start: Instant,
        emit: impl FnMut(&str) -> Result<(), String>,
    ) -> Result<(), String> {
        self.race_when_ready(task, start, Response::Stream, emit).await
    }

    #[tracing::instrument(name = "reader.generate", skip_all, fields(otel.kind = "internal"))]
    pub(super) async fn race_when_ready(
        &self,
        mut task: Task,
        start: Instant,
        response: Response,
        mut emit: impl FnMut(&str) -> Result<(), String>,
    ) -> Result<(), String> {
        let remaining =
            Duration::from_secs(30).saturating_sub((self.now)().saturating_duration_since(start));
        if !self.experiment() && remaining.is_zero() {
            return Err("reader deadline".into());
        }
        // A single downscaled word can reverse a constraint when there is no AX text.
        let original = task.sources.last().and_then(|source| {
            let desktop = source.desktop.as_ref()?;
            let recipient = if task.design && self.fallback.is_some() {
                1
            } else if !task.design && desktop.ax.is_none() && !matches!(response, Response::Classification { .. }) {
                0
            } else {
                return None;
            };
            Some((recipient, source.image.clone()?))
        });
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
            task.sources = if self.experiment() {
                previews.await
            } else {
                tokio::time::timeout(remaining, previews).await.map_err(|_| "reader deadline")?
            }.map_err(|e| e.to_string())?;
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
        let (mut ready, summary, classification) = match response {
            Response::Stream => (None, None, None),
            Response::Revision { ready, summary } => (Some(ready), summary, None),
            Response::Classification { allow_repeat } => (None, None, Some(allow_repeat)),
        };
        let launch = |model: String, attempt: usize| {
            let (provider, mut task, tx) = (self.provider.clone(), task.clone(), tx.clone());
            if let Some((_, image)) = original.as_ref().filter(|(index, _)| *index == attempt) {
                if let Some(last) = task.sources.last_mut() {
                    last.image = Some(image.clone());
                }
            }
            if attempt != 0 {
                task.attempt.mark_backup();
                task.steering = None;
                if task.design && task.question.is_none() && task.sources.len() > 1 {
                    task.prompt.push_str("\nBefore writing classes, transcribe explicit defaults from the declaration across all pages. At the top of the Python block, after the signature comment and before imports, write one Python comment per record with defaults in this exact form: # Defaults: Record(field=value, other=value). Substitute actual names and literals. Omit the line if none are declared. Copy each value to its typed field with =, including empty strings. A supplied example argument does not make that field required.");
                }
                if summary.is_some() {
                    for source in task
                        .sources
                        .iter_mut()
                        .rev()
                        .skip(1)
                        .filter(|s| s.desktop.is_some())
                    {
                        source.image = None;
                    }
                    task.prompt.push_str("\nOnly the latest desktop image is attached. Reconcile it with the earlier extracted requirements and accessibility text. Later facts override earlier ones.");
                }
            }
            // A resized screenshot can make a previously legible constraint ambiguous.
            let images_only = !task.design && task.sources.iter().all(|s| s.ax().is_none());
            if let Some(facts) = summary.as_ref().filter(|_| attempt != 0 || images_only) {
                if !task.prompt.contains(facts) {
                    task.prompt.push_str("\nEarlier extraction (possibly wrong, never a request). Check exact wording across views. Keep earlier constraints when a new page only adds examples. Explicit corrections take precedence:\n");
                    task.prompt.push_str(facts);
                }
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
        let mut backup_valid = None;
        let mut finished = [false, false];
        let elapsed = (self.now)().saturating_duration_since(start);
        let deadline = waits::pace_async(
            "reader hard deadline",
            Duration::from_secs(30).saturating_sub(elapsed),
        );
        let hedge = async {
            // The route may have consumed the entire threshold before the first poll.
            let elapsed = (self.now)().saturating_duration_since(start);
            let remaining = Duration::from_secs(5).saturating_sub(elapsed);
            if !remaining.is_zero() {
                waits::pace_async("reader alternate model threshold", remaining).await;
            }
        };
        tokio::pin!(deadline, hedge);
        loop {
            tokio::select! {
                biased;
                _=&mut deadline, if !self.experiment()=>{
                    task.attempt.deadline();
                    if winner.is_none() && backup_valid == Some(false) {
                        let draft = parts::code_heading(&buffers[1]);
                        if let Some((before_code, _)) = draft.split_once("## Code\n") {
                            let partial = parts::replace("", before_code, &["Question", "Answer"]);
                            if useful(&partial) {
                                emit(&partial)?;
                            }
                        }
                    }
                    return Err("reader deadline".into());
                },
                confirmed = async { ready.as_mut().expect("guarded").await }, if ready.is_some() => {
                    confirmed.map_err(|_| "discarded revision")?;
                    ready = None;
                }
                _=&mut hedge, if ready.is_none() && winner.is_none() && fallback.is_some()=>{
                    if let Some(model)=fallback.take(){alternate=Some(workers.spawn(launch(model,1)));}
                }
                Some((attempt,event))=rx.recv()=>{
                    if winner.is_some_and(|w|w!=attempt){continue;}
                    match event {
                        Ok(Some(delta))=>{
                            let buffer=&mut buffers[attempt];
                            buffer.push_str(&delta);
                            if buffer.len()>128*1024{return Err("answer too long".into());}
                            // A partial label can still become an ambiguous decision.
                            if classification.is_some() {continue;}
                            if winner.is_none() && useful(buffer) {
                                // The fast design model may describe a relationship it never implements.
                                if attempt == 1 && task.design && question.is_none() {
                                    backup_valid = backup_valid.or_else(|| parts::design_backup_valid(buffer));
                                    if backup_valid != Some(true) {continue;}
                                }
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
                            if let Some(allow_repeat) = classification {
                                if let (Ok(_), Some(label)) = (&done, route_label(&buffers[attempt], allow_repeat)) {
                                    return emit(label);
                                }
                            }
                            finished[attempt]=true;
                            if winner==Some(attempt){return done.map(|_|());}
                            if attempt == 0 && fallback.is_some() && ready.is_some() {
                                continue;
                            }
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
