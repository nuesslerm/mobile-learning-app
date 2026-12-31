//! The two groups: `state` answers `state.get/set`, `state.watch` answers `state.subscribe` with the scope's values and then pushes each write
//! to the scope as a `state.changed` event until the peer is gone or falls behind the retained tail.
use crate::application::follow_scope::{FollowScope, FollowScopeHandler};
use crate::application::hub::StateHub;
use crate::application::read_value::{ReadValue, ReadValueHandler};
use crate::application::swap_value::{SwapValue, SwapValueHandler};
use crate::application::write_value::{WriteValue, WriteValueHandler};
use agent_api_proto::{GroupName, Response};
use agent_api_state::{self as state, watch};
use async_trait::async_trait;
use rca_agent_core::{Call, Group, Served};
use std::sync::Arc;
use use_case::UseCase;

const SERVED: [Served; 3] = [Served::service(state::GET, &[]), Served::service(state::SET, &[]), Served::service(state::COMPARE_AND_SET, &[])];
const WATCH_SERVED: [Served; 1] = [Served::service(watch::SUBSCRIBE, &[])];

pub struct StateGroup {
    read: UseCase<ReadValue>,
    write: UseCase<WriteValue>,
    swap: UseCase<SwapValue>,
}

impl StateGroup {
    pub fn new(hub: Arc<StateHub>) -> StateGroup {
        StateGroup { read: UseCase::bind(ReadValueHandler::new(hub.clone())), write: UseCase::bind(WriteValueHandler::new(hub.clone())), swap: UseCase::bind(SwapValueHandler::new(hub)) }
    }
}

#[async_trait]
impl Group for StateGroup {
    fn name(&self) -> GroupName {
        state::GROUP
    }

    fn methods(&self) -> &[Served] {
        &SERVED
    }

    async fn handle(&self, call: Call<'_>) -> Response {
        let Call { id, method, params, .. } = call;
        match method {
            state::GET => match state::Key::parse(params) {
                Ok(state::Key { scope, key }) => match self.read.run(ReadValue { scope, key }).await {
                    Ok(value) => Response::result(id, state::get_result(value)),
                },
                Err(e) => e.response(id),
            },
            state::SET => match state::SetArgs::parse(params) {
                Ok(args) => match self.write.run(WriteValue { scope: args.key.scope, key: args.key.key, value: args.value }).await {
                    Ok(()) => Response::result(id, state::set_result()),
                    Err(why) => Response::error(id, state::STATE_UNAVAILABLE, why),
                },
                Err(e) => e.response(id),
            },
            state::COMPARE_AND_SET => match (state::SetArgs::parse(params), params.get("expected")) {
                (Ok(args), Some(expected)) => match self.swap.run(SwapValue { scope: args.key.scope, key: args.key.key, expected: expected.clone(), next: args.value }).await {
                    Ok(result) => Response::result(id, result),
                    Err(why) => Response::error(id, state::STATE_UNAVAILABLE, why),
                },
                (Err(e), _) => e.response(id),
                (_, None) => agent_api_proto::ParamError("expected is required".into()).response(id),
            },
            other => unreachable!("the state group does not serve {}", other.name()),
        }
    }
}

pub struct StateWatchGroup {
    follow: UseCase<FollowScope>,
}

impl StateWatchGroup {
    pub fn new(hub: Arc<StateHub>) -> StateWatchGroup {
        StateWatchGroup { follow: UseCase::bind(FollowScopeHandler::new(hub)) }
    }
}

#[async_trait]
impl Group for StateWatchGroup {
    fn name(&self) -> GroupName {
        watch::GROUP
    }

    fn methods(&self) -> &[Served] {
        &WATCH_SERVED
    }

    async fn handle(&self, call: Call<'_>) -> Response {
        let Call { id, method, params, connection, .. } = call;
        debug_assert_eq!(method, watch::SUBSCRIBE);
        let p = match watch::SubscribeParams::parse(params) {
            Ok(p) => p,
            Err(e) => return e.response(id),
        };
        let Ok((opened, changes)) = self.follow.run(FollowScope { scope: p.scope, after_seq: p.after_seq, sink: connection.sink() }).await;
        connection.follow(changes.topic, changes.job);
        match serde_json::to_value(&opened) {
            Ok(result) => Response::result(id, result),
            Err(e) => Response::error(id, "INTERNAL", e.to_string()),
        }
    }
}
