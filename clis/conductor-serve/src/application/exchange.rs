//! What every use case does with the agent and the store: a write reaches the agent once, however often the desktop repeats it.
use super::ports::{Agent, Claim, State, Write};
use agent_api_agent::{HistoryParams, HistoryResult, THREAD_HISTORY};
use agent_api_proto::{Event, Method};
use serde_json::{json, Value};

pub(super) struct Exchange<'a> {
    pub agent: &'a mut dyn Agent,
    pub state: &'a mut dyn State,
}

impl Exchange<'_> {
    pub(super) fn history_events(&mut self, thread: &str) -> Result<Vec<Event>, String> {
        let mut params = HistoryParams {
            thread: thread.into(),
            limit: Some(200),
            include_created_at: Some(true),
            ..Default::default()
        };
        let mut events = Vec::new();
        let mut snapshot_end = None;
        loop {
            let result = self.agent.call(THREAD_HISTORY, params.to_value())?;
            let page: HistoryResult =
                serde_json::from_value(result).map_err(|e| format!("Invalid RCA history: {e}"))?;
            let end = *snapshot_end.get_or_insert(page.last_seq);
            let page_events = page.events().map_err(|e| e.to_string())?;
            let last = page_events
                .last()
                .map_or(params.after_seq, |event| event.seq);
            events.extend(page_events.into_iter().take_while(|event| event.seq <= end));
            if !page.more || last >= end {
                return Ok(events);
            }
            if last <= params.after_seq {
                return Err("RCA history page did not advance".into());
            }
            params.after_seq = last;
        }
    }

    pub(super) fn mapped_id(&self, kind: Write, id: &str, pointer: &str) -> Result<String, String> {
        id_at(&self.mapping(kind, id)?, pointer)
    }

    pub(super) fn mapping(&self, kind: Write, id: &str) -> Result<Value, String> {
        self.state.result(kind, id)?
            .ok_or_else(|| format!("Conductor {kind:?} has no RCA mapping"))
    }

    pub(super) fn write(
        &mut self,
        kind: Write,
        id: &str,
        method: Method,
        params: Value,
        context: Value,
    ) -> Result<Value, String> {
        let mut request = params.clone();
        let request_context = if kind == Write::Turn {
            if let Some(fields) = request.as_object_mut() {
                fields.remove("provider_events");
                fields.remove("reasoning_effort");
                fields.remove("interaction_mode");
                fields.remove("fast_mode");
                fields.remove("checkpoint_alias_prefix");
            }
            json!({"user_message": context["user_message"]})
        } else {
            context.clone()
        };
        let claim = self.state.claim(
            kind,
            id,
            &json!({"params":request,"context":request_context}),
        )?;
        match claim {
            Claim::Acquired => {
                let result = self.agent.call(method, params)?;
                self.state.complete(kind, id, &result, &context)?;
                Ok(result)
            }
            Claim::Completed(result) => Ok(result),
            Claim::Conflict => Err(format!("Conflicting duplicate Conductor {kind:?}")),
            Claim::Pending => Err(format!("Conductor {kind:?} is awaiting its RCA outcome")),
        }
    }
}

pub(super) fn id_at(result: &Value, path: &str) -> Result<String, String> {
    result
        .pointer(path)
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .ok_or_else(|| format!("RCA response omitted {path}"))
}
