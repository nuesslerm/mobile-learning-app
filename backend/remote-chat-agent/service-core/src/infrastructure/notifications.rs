//! The `service.notifications` group (`agent-api-service`): the journal of what happened that someone who was not looking would want to hear
//! about (`application::notifications`), read, followed, and written from the events the thread engine records.
use crate::application::notifications::follow_notifications::{FollowNotifications, FollowNotificationsHandler};
use crate::application::notifications::post_notification::{PostNotification, PostNotificationHandler};
use crate::application::notifications::read_notifications::{ReadNotifications, ReadNotificationsHandler};
use crate::application::notifications::Journal;
use crate::application::ports::ActivityClock;
use agent_api_agent::{FinishReason, ThreadEvent};
use agent_api_proto::{GroupName, Response};
use agent_api_service::notifications::{self as api, cause, SinceParams, SubscribeParams};
use async_trait::async_trait;
use rca_agent_core::{Call, Group, Served};
use rca_group_agent::ThreadEngine;
use std::sync::Arc;
use use_case::{blocking, UseCase};

const SERVED: [Served; 2] = [Served::service(api::SINCE, &[]), Served::service(api::SUBSCRIBE, &[])];

pub struct Notifications {
    journal: Arc<Journal>,
    follow: UseCase<FollowNotifications>,
}

/// The news an event of a thread is, if it is any: a turn that completed or failed, or one that waits for an answer.
fn news_of(event: &ThreadEvent) -> Option<(&'static str, String)> {
    Some(match event {
        ThreadEvent::TurnFinished { reason: FinishReason::Completed, .. } => (cause::TURN_COMPLETED, "Finished".to_string()),
        ThreadEvent::TurnFinished { reason: FinishReason::Failed, .. } => (cause::TURN_FAILED, "The turn failed".to_string()),
        ThreadEvent::ApprovalRequested { tool, .. } => (cause::APPROVAL_REQUESTED, format!("Waiting for approval to run {tool}")),
        ThreadEvent::InputRequested { prompt, .. } => (cause::INPUT_REQUESTED, prompt.clone()),
        _ => return None,
    })
}

impl Notifications {
    /// `epoch` names this run of the service: it must differ between runs.
    pub fn new(clock: Arc<dyn ActivityClock>, epoch: String) -> Arc<Notifications> {
        let journal = Arc::new(Journal::new(clock, epoch));
        Arc::new(Notifications { follow: UseCase::bind(FollowNotificationsHandler::new(journal.clone())), journal })
    }

    /// Makes the entry an event of a thread is news for, if it is.
    pub fn hear(&self, engine: &dyn ThreadEngine, thread: &str, event: &ThreadEvent) {
        let Some((cause, body)) = news_of(event) else { return };
        let Ok(()) = blocking::UseCase::bind(PostNotificationHandler::new(&self.journal, engine)).run(PostNotification { thread: thread.into(), cause, body });
    }
}

pub struct NotificationsGroup {
    notifications: Arc<Notifications>,
}

impl NotificationsGroup {
    pub fn new(notifications: Arc<Notifications>) -> NotificationsGroup {
        NotificationsGroup { notifications }
    }
}

#[async_trait]
impl Group for NotificationsGroup {
    fn name(&self) -> GroupName {
        api::GROUP
    }

    fn methods(&self) -> &[Served] {
        &SERVED
    }

    async fn handle(&self, call: Call<'_>) -> Response {
        let Call { id, method, params, connection, .. } = call;
        match method {
            api::SINCE => match SinceParams::parse(params) {
                Ok(asked) => {
                    let Ok(kept) = blocking::UseCase::bind(ReadNotificationsHandler::new(&self.notifications.journal)).run(ReadNotifications(asked));
                    Response::result(id, serde_json::to_value(kept).unwrap_or_default())
                }
                Err(e) => e.response(id),
            },
            api::SUBSCRIBE => match SubscribeParams::parse(params) {
                Ok(asked) => {
                    let Ok((answer, entries)) = self.notifications.follow.run(FollowNotifications { asked, sink: connection.sink() }).await;
                    connection.follow(entries.topic, entries.job);
                    Response::result(id, serde_json::to_value(answer).unwrap_or_default())
                }
                Err(e) => e.response(id),
            },
            other => unreachable!("the notifications group does not serve {}", other.name()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ActivityClock, Notifications};
    use crate::application::notifications::BODY_MAX;
    use agent_api_agent::{FinishReason, ThreadEvent};
    use rca_group_agent::testing::MemoryThreads;
    use rca_group_agent::{NewThread, ThreadEngine};
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::Arc;

    struct Tick(AtomicU64);

    impl ActivityClock for Tick {
        fn now_ms(&self) -> u64 {
            self.0.fetch_add(1, Ordering::SeqCst)
        }
    }

    #[test]
    fn given_the_events_of_a_turn_when_the_journal_hears_them_then_only_a_finish_a_failure_and_a_wait_are_news_and_each_names_the_thread_and_its_workspace() {
        // Given a thread in a workspace and a journal
        let engine = MemoryThreads::default();
        engine.create(NewThread { id: "t1".into(), title: "Fix the build".into(), workspace: Some("w1".into()), driver: None, model: None }).unwrap();
        let j = Notifications::new(Arc::new(Tick(AtomicU64::new(1))), "epoch-1234".into());
        // When it hears a start, a delta, a finish, a failure, an interrupt, a question and a permission request
        for event in [
            ThreadEvent::TurnStarted {},
            ThreadEvent::message_delta(agent_api_agent::Role::Assistant, "hi".into()),
            ThreadEvent::TurnFinished { reason: FinishReason::Completed, cause: None, provider_completion: None },
            ThreadEvent::TurnFinished { reason: FinishReason::Failed, cause: None, provider_completion: None },
            ThreadEvent::TurnFinished { reason: FinishReason::Interrupted, cause: None, provider_completion: None },
            ThreadEvent::InputRequested { request: "r".into(), prompt: "x".repeat(300), options: vec![], questions: vec![] },
            ThreadEvent::ApprovalRequested { approval: "p".into(), tool: "bash".into(), args: serde_json::json!({}) },
        ] {
            j.hear(&engine, "t1", &event);
        }
        // Then four entries were made, in order, each with the thread's title and workspace, and the long prompt is cut
        let kept = j.journal.since(0, None);
        assert_eq!(kept.iter().map(|n| (n.seq, n.cause.as_str())).collect::<Vec<_>>(), [(1, "turn.completed"), (2, "turn.failed"), (3, "input.requested"), (4, "approval.requested")]);
        assert!(kept.iter().all(|n| n.title == "Fix the build" && n.thread_id.as_deref() == Some("t1") && n.workspace.as_deref() == Some("w1")));
        assert_eq!((kept[2].body.chars().count(), kept[3].body.as_str()), (BODY_MAX, "Waiting for approval to run bash"));
        // And a thread the engine does not have is still news, with a title of the journal's own
        j.hear(&engine, "ghost", &ThreadEvent::TurnFinished { reason: FinishReason::Completed, cause: None, provider_completion: None });
        assert_eq!(j.journal.since(4, None)[0].title, "Agent");
    }
}
