use crate::application::exchange::{id_at, Exchange};
use crate::application::ports::{Agent, State, Write};
use crate::domain::operation::Mapped;
use agent_api_agent::{InterruptParams, TURN_INTERRUPT};
use serde_json::Value;
use use_case::blocking::{Handler, Message};

pub struct CancelTurn {
    pub chat: String,
    pub turn: Option<String>,
}

impl Message for CancelTurn {
    type Output = Mapped;
    type Error = String;
}

pub struct CancelTurnHandler<'a>(Exchange<'a>);

impl<'a> CancelTurnHandler<'a> {
    pub fn new(agent: &'a mut dyn Agent, state: &'a mut dyn State) -> Self {
        Self(Exchange { agent, state })
    }
}

impl Handler<CancelTurn> for CancelTurnHandler<'_> {
    fn handle(&mut self, CancelTurn { chat, turn }: CancelTurn) -> Result<Mapped, String> {
        let Some(mapped) = self.0.state.result(Write::Chat, &chat)? else {
            return Ok(Mapped::Forward);
        };
        let thread = id_at(&mapped, "/thread/id")?;
        let turn = turn.ok_or("Conductor cancel did not identify a turn")?;
        let started = self.0.mapping(Write::Turn, &turn)?;
        if started["thread"].as_str() != Some(&thread) {
            return Err("Conductor cancel names a turn from a different chat".into());
        }
        let params = InterruptParams {
            thread,
            turn: Some(id_at(&started, "/turn")?),
        };
        self.0.write(Write::Cancel, &turn, TURN_INTERRUPT, params.to_value(), Value::Null)?;
        Ok(Mapped::Reply(Value::Null))
    }
}
