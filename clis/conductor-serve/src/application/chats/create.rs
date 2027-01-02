use crate::application::exchange::Exchange;
use crate::application::ports::{Agent, State, Write};
use crate::domain::operation::Mapped;
use agent_api_agent::{CreateParams, THREAD_CREATE};
use serde_json::Value;
use use_case::blocking::{Handler, Message};

pub struct CreateChat<'a> {
    pub id: &'a str,
    pub workspace: &'a str,
    pub driver: &'a str,
    pub model: Option<&'a str>,
}

impl Message for CreateChat<'_> {
    type Output = Mapped;
    type Error = String;
}

pub struct CreateChatHandler<'a>(Exchange<'a>);

impl<'a> CreateChatHandler<'a> {
    pub fn new(agent: &'a mut dyn Agent, state: &'a mut dyn State) -> Self {
        Self(Exchange { agent, state })
    }
}

impl Handler<CreateChat<'_>> for CreateChatHandler<'_> {
    fn handle(&mut self, CreateChat { id, workspace, driver, model }: CreateChat<'_>) -> Result<Mapped, String> {
        let remote = self.0.mapped_id(Write::Workspace, workspace, "/workspace")?;
        let params = CreateParams {
            thread: Some(id.into()),
            workspace: Some(remote),
            driver: Some(driver.into()),
            model: model.map(str::to_owned),
            title: None,
        };
        self.0.write(
            Write::Chat,
            id,
            THREAD_CREATE,
            params.to_value(),
            Value::Null,
        )?;
        Ok(Mapped::Forward)
    }
}
