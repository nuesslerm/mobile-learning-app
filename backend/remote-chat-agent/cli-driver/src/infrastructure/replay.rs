//! Only a controlled run supplies a consumer. Keep private bytes off the event and telemetry paths.
use crate::application::ports::ReplaySink;
use crate::domain::{ExecEvent, TurnRequest};
use serde_json::{json, Value};

pub struct Replay {
    sink: ReplaySink,
    id: String,
    request: Value,
    response: String,
    tools: Vec<Value>,
}

impl Replay {
    pub fn new(sink: ReplaySink, id: String, request: Value) -> Self {
        Self {
            sink,
            id,
            request,
            response: String::new(),
            tools: Vec::new(),
        }
    }

    pub fn turn(sink: ReplaySink, id: String, req: &TurnRequest) -> Self {
        Self::new(
            sink,
            id,
            json!({
                "model":req.model,"effort":req.reasoning_effort,"provider":req.instance_id,
                "context":{"resume":req.resume,"thread":req.thread_id,"run":req.run_id,"mode":req.interaction_mode},
                "parts":[{"type":"text","text":req.prompt}]
            }),
        )
    }

    pub fn wire(&mut self, message: Value) {
        self.request["wire"] = message;
    }

    pub fn event(&mut self, event: &ExecEvent) {
        match event {
            ExecEvent::Text(s) => self.response.push_str(s),
            ExecEvent::ToolStarted { id, name, input } => self.tools.push(json!({"id":id,"name":name,"input":input})),
            ExecEvent::ToolFinished { id, output, ok } => self.tools.push(json!({"id":id,"output":output,"ok":ok})),
            _ => {}
        }
    }

    pub fn finish(mut self, outcome: &str) {
        self.request["invocation"] = Value::from(self.id.clone());
        self.request["response"] = Value::from(self.response);
        self.request["exchanges"] = Value::from(self.tools);
        self.request["outcome"] = Value::from(outcome);
        (self.sink)(self.id, self.request);
    }
}
