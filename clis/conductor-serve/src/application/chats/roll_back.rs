use crate::application::exchange::{id_at, Exchange};
use crate::application::ports::{Agent, Claim, State, Write};
use crate::domain::operation::Mapped;
use agent_api_agent::lifecycle::{live_events, THREAD_ROLLBACK};
use serde_json::{json, Value};
use use_case::blocking::{Handler, Message};

pub struct RollBackChat {
    pub chat: String,
    pub session: String,
    /// How many of the newest turns to take back.
    pub count: usize,
    pub rpc_id: i64,
    pub invoke_id: i64,
}

impl Message for RollBackChat {
    type Output = Mapped;
    type Error = String;
}

pub struct RollBackChatHandler<'a>(Exchange<'a>);

impl<'a> RollBackChatHandler<'a> {
    pub fn new(agent: &'a mut dyn Agent, state: &'a mut dyn State) -> Self {
        Self(Exchange { agent, state })
    }
}

impl Handler<RollBackChat> for RollBackChatHandler<'_> {
    fn handle(&mut self, RollBackChat { chat, session, count, rpc_id, invoke_id }: RollBackChat) -> Result<Mapped, String> {
        let Some(mapped) = self.0.state.result(Write::Chat, &chat)? else {
            return Ok(Mapped::Forward);
        };
        let thread = id_at(&mapped, "/thread/id")?;
        let key = json!([chat, session, invoke_id, rpc_id]).to_string();
        if let Some(receipt) = self.0.state.result(Write::Rollback, &key)? {
            if receipt["count"] != count {
                return Err("Conductor rollback was repeated with a different turn count".into());
            }
            return Ok(Mapped::SidecarReply(rpc_id, Value::Null));
        }
        let events = self.0.history_events(&thread)?;
        let turns: Vec<_> = live_events(&events)
            .filter(|event| event.kind == "turn.started")
            .filter_map(|event| event.turn.as_deref())
            .collect();
        let retained = count.checked_add(1).and_then(|offset| turns.len().checked_sub(offset))
            .and_then(|index| turns.get(index))
            .ok_or("Conductor rollback has no target in RCA history")?;
        let tip = turns.last().ok_or("Conductor rollback has no RCA turns")?;
        let params = json!({"thread":thread,"turn":retained,"restore_files":false,
                            "codex":{"session":session,"expected_tip":tip}});
        let request = json!({"params":params,"count":count});
        match self.0.state.claim(Write::Rollback, &key, &request)? {
            Claim::Acquired => {
                self.0.agent.call(THREAD_ROLLBACK, params)?;
                self.0.state.complete(Write::Rollback, &key, &json!({"count":count}), &Value::Null)?;
            }
            Claim::Completed(_) => {}
            Claim::Pending => return Err("Conductor rollback is awaiting its RCA outcome".into()),
            Claim::Conflict => return Err("Conflicting duplicate Conductor rollback".into()),
        }
        Ok(Mapped::SidecarReply(rpc_id, Value::Null))
    }
}
