//! The two groups: `schedules` answers the methods that keep and run schedules, `schedules.watch` answers `schedule.subscribe` with the schedules as
//! they are and then pushes each event of the stream until the peer is gone or falls behind the retained tail.
use super::schedules::Schedules;
use crate::application::delete_schedule::DeleteSchedule;
use crate::application::failure::Failure;
use crate::application::follow_schedules::FollowSchedules;
use crate::application::list_runs::ListRuns;
use crate::application::list_schedules::ListSchedules;
use crate::application::rotate_webhook_token::RotateWebhookToken;
use crate::application::run_schedule::RunSchedule;
use crate::application::save_schedule::SaveSchedule;
use crate::application::switch_schedule::SwitchSchedule;
use agent_api_proto::{GroupName, Response};
use agent_api_schedules::watch::{self, SubscribeParams};
use agent_api_schedules::{self as api, IdParams, ListParams, ListResult, RunsParams, RunsResult, SetEnabledParams, UpsertParams};
use async_trait::async_trait;
use rca_agent_core::{Call, Group, Served};
use serde::Serialize;
use serde_json::Value;
use std::sync::Arc;

// `schedule.runNow` starts a turn of a CLI, which the model of that turn then calls the MCP tools of;
// the CLI detection and the checkpoint it takes first are `cli_detect` and `git_checkpoint`, named here so this crate keeps no dependency on exec-git.
const SERVED: [Served; 7] = [Served::service(api::LIST, &[]), Served::service(api::UPSERT, &[]), Served::service(api::SET_ENABLED, &[]), Served::service(api::DELETE, &[]), Served::cli(api::RUN_NOW, &["cli_detect", "git_checkpoint"]), Served::service(api::ROTATE_WEBHOOK_TOKEN, &[]), Served::service(api::RUNS, &[])];
const WATCH_SERVED: [Served; 1] = [Served::service(watch::SUBSCRIBE, &[])];

pub struct ScheduleGroup {
    schedules: Arc<Schedules>,
}

impl ScheduleGroup {
    pub fn new(schedules: Arc<Schedules>) -> ScheduleGroup {
        ScheduleGroup { schedules }
    }
}

fn answer<T: Serialize>(id: Value, result: Result<T, Failure>) -> Response {
    match result.map(|r| serde_json::to_value(r)) {
        Ok(Ok(value)) => Response::result(id, value),
        Ok(Err(e)) => Response::error(id, "INTERNAL", e.to_string()),
        Err(failure) => Response::error(id, &failure.code, failure.message),
    }
}

#[async_trait]
impl Group for ScheduleGroup {
    fn name(&self) -> GroupName {
        api::GROUP
    }

    fn methods(&self) -> &[Served] {
        &SERVED
    }

    async fn handle(&self, call: Call<'_>) -> Response {
        let Call { id, method, params, .. } = call;
        macro_rules! parsed {
            ($parse:expr) => {
                match $parse {
                    Ok(p) => p,
                    Err(e) => return e.response(id),
                }
            };
        }
        match method {
            api::LIST => {
                parsed!(ListParams::parse(params));
                answer(id, self.schedules.list.run(ListSchedules).await.map(|tasks| ListResult { tasks }))
            }
            api::UPSERT => {
                let p = parsed!(UpsertParams::parse(params));
                answer(id, self.schedules.save.run(SaveSchedule(p)).await)
            }
            api::SET_ENABLED => {
                let p = parsed!(SetEnabledParams::parse(params));
                answer(id, self.schedules.switch.run(SwitchSchedule { id: p.id, enabled: p.enabled }).await)
            }
            api::DELETE => {
                let p = parsed!(IdParams::parse(params));
                answer(id, self.schedules.delete.run(DeleteSchedule { id: p.id }).await)
            }
            api::RUN_NOW => {
                let p = parsed!(IdParams::parse(params));
                answer(id, self.schedules.run_now.run(RunSchedule { id: p.id }).await)
            }
            api::ROTATE_WEBHOOK_TOKEN => {
                let p = parsed!(IdParams::parse(params));
                answer(id, self.schedules.rotate_token.run(RotateWebhookToken { id: p.id }).await)
            }
            api::RUNS => {
                let p = parsed!(RunsParams::parse(params));
                answer(id, self.schedules.list_runs.run(ListRuns { schedule: p.id }).await.map(|runs| RunsResult { runs }))
            }
            other => unreachable!("the schedules group does not serve {}", other.name()),
        }
    }
}

pub struct ScheduleWatchGroup {
    schedules: Arc<Schedules>,
}

impl ScheduleWatchGroup {
    pub fn new(schedules: Arc<Schedules>) -> ScheduleWatchGroup {
        ScheduleWatchGroup { schedules }
    }
}

#[async_trait]
impl Group for ScheduleWatchGroup {
    fn name(&self) -> GroupName {
        watch::GROUP
    }

    fn methods(&self) -> &[Served] {
        &WATCH_SERVED
    }

    async fn handle(&self, call: Call<'_>) -> Response {
        let Call { id, method, params, connection, .. } = call;
        debug_assert_eq!(method, watch::SUBSCRIBE);
        let p = match SubscribeParams::parse(params) {
            Ok(p) => p,
            Err(e) => return e.response(id),
        };
        match self.schedules.follow.run(FollowSchedules { after_seq: p.after_seq, sink: connection.sink() }).await {
            Ok((opened, changes)) => {
                connection.follow(changes.topic, changes.job);
                answer(id, Ok::<_, Failure>(opened))
            }
            Err(failure) => Response::error(id, &failure.code, failure.message),
        }
    }
}
