use crate::application::exchange::Exchange;
use crate::application::ports::{Agent, State, Write};
use crate::domain::operation::Mapped;
use crate::domain::history::{event_rows, transcript_rows};
use agent_api_agent::{TranscriptParams, TranscriptResult, THREAD_TRANSCRIPT};
use serde_json::Value;
use use_case::blocking::{Handler, Message};

pub struct ShowHistory<'a> {
    pub chat: &'a str,
    pub limit: usize,
    pub offset: usize,
}

impl Message for ShowHistory<'_> {
    type Output = Mapped;
    type Error = String;
}

pub struct ShowHistoryHandler<'a>(Exchange<'a>);

impl<'a> ShowHistoryHandler<'a> {
    pub fn new(agent: &'a mut dyn Agent, state: &'a mut dyn State) -> Self {
        Self(Exchange { agent, state })
    }
}

impl Handler<ShowHistory<'_>> for ShowHistoryHandler<'_> {
    fn handle(&mut self, ShowHistory { chat, limit, offset }: ShowHistory<'_>) -> Result<Mapped, String> {
        let thread = self.0.mapped_id(Write::Chat, chat, "/thread/id")?;
        let identities = self.0.state.history_identities(chat)?;
        let rows = if identities
            .values()
            .any(|identity| identity.provider_config.is_some())
        {
            let events = self.0.history_events(&thread)?;
            event_rows(chat, &thread, &identities, &events)?
        } else {
            let result = self.0
                .agent
                .call(THREAD_TRANSCRIPT, TranscriptParams { thread }.to_value())?;
            let transcript: TranscriptResult = serde_json::from_value(result)
                .map_err(|e| format!("Invalid RCA transcript: {e}"))?;
            transcript_rows(chat, &transcript, &identities)
        };
        Ok(Mapped::Reply(Value::Array(
            rows.into_iter().skip(offset).take(limit).collect(),
        )))
    }
}
