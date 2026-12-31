use crate::application::exchange::{id_at, Exchange};
use crate::application::ports::{Agent, State, Write};
use crate::domain::operation::Mapped;
use crate::domain::wire::codex_usage;
use agent_api_agent::lifecycle::live_events;
use use_case::blocking::{Handler, Message};

pub struct ShowContextUsage {
    pub chat: String,
    pub rpc_id: i64,
}

impl Message for ShowContextUsage {
    type Output = Mapped;
    type Error = String;
}

pub struct ShowContextUsageHandler<'a>(Exchange<'a>);

impl<'a> ShowContextUsageHandler<'a> {
    pub fn new(agent: &'a mut dyn Agent, state: &'a mut dyn State) -> Self {
        Self(Exchange { agent, state })
    }
}

impl Handler<ShowContextUsage> for ShowContextUsageHandler<'_> {
    fn handle(&mut self, ShowContextUsage { chat, rpc_id }: ShowContextUsage) -> Result<Mapped, String> {
        let Some(mapping) = self.0.state.result(Write::Chat, &chat)? else {
            return Ok(Mapped::Forward);
        };
        let thread = id_at(&mapping, "/thread/id")?;
        let events = self.0.history_events(&thread)?;
        let result = codex_usage(&chat, live_events(&events))?;
        Ok(Mapped::SidecarReply(rpc_id, result))
    }
}
