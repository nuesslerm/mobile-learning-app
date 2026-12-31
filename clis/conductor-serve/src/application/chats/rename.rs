use crate::application::exchange::{id_at, Exchange};
use crate::application::ports::{Agent, State, Write};
use crate::domain::operation::Mapped;
use agent_api_agent::{RenameParams, THREAD_RENAME};
use use_case::blocking::{Handler, Message};

/// A chat the agent service does not know keeps its new name in the desktop only.
pub struct RenameChat<'a> {
    pub chat: &'a str,
    pub title: &'a str,
}

impl Message for RenameChat<'_> {
    type Output = Mapped;
    type Error = String;
}

pub struct RenameChatHandler<'a>(Exchange<'a>);

impl<'a> RenameChatHandler<'a> {
    pub fn new(agent: &'a mut dyn Agent, state: &'a mut dyn State) -> Self {
        Self(Exchange { agent, state })
    }
}

impl Handler<RenameChat<'_>> for RenameChatHandler<'_> {
    fn handle(&mut self, RenameChat { chat, title }: RenameChat<'_>) -> Result<Mapped, String> {
        if let Some(mapped) = self.0.state.result(Write::Chat, chat)? {
            let params = RenameParams {
                thread: id_at(&mapped, "/thread/id")?,
                title: title.into(),
            };
            self.0.agent.call(THREAD_RENAME, params.to_value())?;
        }
        Ok(Mapped::Forward)
    }
}
