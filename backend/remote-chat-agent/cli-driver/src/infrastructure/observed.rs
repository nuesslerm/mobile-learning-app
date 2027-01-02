//! Measure at the provider boundary without a second channel, consumer or buffering policy.
use crate::domain::{Driver, ExecEvent, TurnRequest};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use telemetry_model::{
    model::{Invocation, Progress},
    redact::Redactor,
};
use tokio::{sync::mpsc, time::Instant};

#[derive(Clone)]
pub(super) struct Stream {
    output: mpsc::Sender<ExecEvent>,
    current: Arc<Mutex<Option<Call>>>,
}

struct Call {
    replay: Option<super::replay::Replay>,
    span: tracing::Span,
    start: Instant,
    identity: Value,
    progress: Progress,
    tool: bool,
}

impl Call {
    fn elapsed(&self) -> u64 {
        self.start.elapsed().as_millis() as u64
    }

    fn usage(&mut self, data: &Value, input: &str, output: &str) {
        if let Some(n) = data[input].as_u64() {
            self.progress.input = Some(n);
        }
        if let Some(n) = data[output].as_u64() {
            self.progress.output = Some(n);
        }
    }

    fn frame(&mut self, kind: &str, data: &Value) {
        self.progress.activity(self.elapsed());
        match kind {
            "result" => {
                self.usage(&data["usage"], "input_tokens", "output_tokens");
                self.progress.cost = data["total_cost_usd"].as_f64();
            }
            "assistant" => self.identity["model"] = data["message"]["model"].clone(),
            "thread/tokenUsage/updated" => self.usage(&data["tokenUsage"]["last"], "inputTokens", "outputTokens"),
            "turn/completed" if data["turn"]["status"] == "interrupted" => self.progress.error = Some("cancelled"),
            "message.updated" if data["info"]["role"] == "assistant" => {
                let info = &data["info"];
                self.identity["model"] = info["modelID"].clone();
                self.usage(&info["tokens"], "input", "output");
                self.progress.cost = info["cost"].as_f64();
            }
            _ => {}
        }
    }

    fn event(&mut self, event: &ExecEvent) -> bool {
        if let Some(replay) = &mut self.replay {
            replay.event(event);
        }
        match event {
            ExecEvent::Done => {
                if self.progress.first.is_some() || self.tool {
                    self.progress.finished = true;
                } else {
                    self.progress.error.get_or_insert("incomplete");
                }
                return true;
            }
            ExecEvent::Error(_) => {
                self.progress.error.get_or_insert("error");
                return true;
            }
            ExecEvent::Text(text) if !text.is_empty() => self.progress.text(self.elapsed()),
            ExecEvent::ToolStarted { .. } => self.tool = true,
            ExecEvent::Reasoning(_) => self.progress.activity(self.elapsed()),
            _ => {}
        }
        false
    }
}

impl Drop for Call {
    fn drop(&mut self) {
        if !self.progress.finished && self.progress.error.is_none() {
            self.progress.error = Some("incomplete");
        }
        if let Some(replay) = self.replay.take() {
            replay.finish(self.progress.outcome(false));
        }
        let record = self
            .progress
            .observation(self.identity.take(), self.elapsed(), false, &Redactor::default());
        self.span.in_scope(|| match record {
            Ok(item) => item.record(),
            Err(reason) => tracing::warn!(event = "model.metadata_rejected", reason),
        });
    }
}

impl Stream {
    pub(super) fn channel(
        driver: Driver,
        req: &TurnRequest,
        linker: &dyn crate::application::ports::Linker,
    ) -> (Self, mpsc::Receiver<ExecEvent>) {
        let (output, rx) = mpsc::channel(256);
        let id = linker.invocation_id().to_string();
        let sink = linker.replay_sink();
        let call = Call {
            replay: sink.map(|sink| super::replay::Replay::turn(sink, id.clone(), req)),
            span: Invocation::span(),
            start: Instant::now(),
            progress: Progress::default(),
            tool: false,
            identity: json!({"invocation":id,"provider":driver.program(),
                "requested_model":req.model.as_deref().unwrap_or("default"),"effort":req.reasoning_effort,"method":"process"}),
        };
        (
            Self {
                output,
                current: Arc::new(Mutex::new(Some(call))),
            },
            rx,
        )
    }

    fn observe(&self, update: impl FnOnce(&mut Call) -> bool) {
        let mut guard = self.current.lock().unwrap_or_else(|e| e.into_inner());
        if guard.as_mut().is_some_and(update) {
            let call = guard.take();
            drop(guard);
            drop(call);
        }
    }

    pub(super) fn frame(&self, kind: &str, data: &Value) {
        self.observe(|c| {
            c.frame(kind, data);
            false
        });
    }

    pub(super) fn wire(&self, make: impl FnOnce() -> Value) {
        self.observe(|c| {
            if let Some(replay) = &mut c.replay {
                replay.wire(make());
            }
            false
        });
    }

    pub(super) fn cancel(&self) {
        self.observe(|c| {
            c.progress.error = Some("cancelled");
            false
        });
    }

    pub(super) async fn send(&self, event: ExecEvent) -> Result<(), mpsc::error::SendError<ExecEvent>> {
        self.observe(|c| c.event(&event));
        self.output.send(event).await
    }

    pub(super) fn try_send(&self, event: ExecEvent) -> Result<(), ()> {
        self.observe(|c| c.event(&event));
        self.output.try_send(event).map_err(|_| ())
    }
}
