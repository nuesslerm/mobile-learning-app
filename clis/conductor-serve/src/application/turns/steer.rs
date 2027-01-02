use crate::application::exchange::{id_at, Exchange};
use crate::application::ports::{Agent, State, Write};
use crate::domain::operation::Mapped;
use agent_api_agent::queue::{SteerParams, TURN_STEER};
use serde_json::{json, Value};
use use_case::blocking::{Handler, Message};

pub struct SteerTurn {
    pub rpc_id: Option<i64>,
    pub chat: String,
    pub user_message: String,
    pub prompt: String,
}

impl Message for SteerTurn {
    type Output = Mapped;
    type Error = String;
}

pub struct SteerTurnHandler<'a>(Exchange<'a>);

impl<'a> SteerTurnHandler<'a> {
    pub fn new(agent: &'a mut dyn Agent, state: &'a mut dyn State) -> Self {
        Self(Exchange { agent, state })
    }
}

impl Handler<SteerTurn> for SteerTurnHandler<'_> {
    fn handle(&mut self, SteerTurn { rpc_id, chat, user_message, prompt }: SteerTurn) -> Result<Mapped, String> {
        let Some(mapped) = self.0.state.result(Write::Chat, &chat)? else {
            return Ok(Mapped::Forward);
        };
        let thread = id_at(&mapped, "/thread/id")?;
        let key = json!([chat, user_message]).to_string();
        let turn = match self.0.state.result(Write::Steer, &key)? {
            Some(receipt) => id_at(&receipt, "/turn")?,
            None => self.0.state.active_turn(&chat, &thread)?
                .ok_or("Conductor chat has no active RCA turn to steer")?,
        };
        let params = SteerParams {
            thread,
            turn: Some(turn),
            prompt: Some(prompt),
            client_message_id: Some(user_message),
            ..Default::default()
        };
        self.0.write(Write::Steer, &key, TURN_STEER, params.to_value(), Value::Null)?;
        Ok(rpc_id.map_or(Mapped::Reply(Value::Null), |id| Mapped::SidecarReply(id, json!({}))))
    }
}
