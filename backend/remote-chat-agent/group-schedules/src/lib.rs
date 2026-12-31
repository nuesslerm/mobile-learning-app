//! The `schedules` and `schedules.watch` groups of the agent API. `domain` decides when a schedule is due, how a webhook request becomes a prompt
//! and whether a token is the schedule's; the ports are what the group stands on (where schedules are kept, the time, fresh ids, and the agent
//! group that starts a turn); the use cases share one `ScheduleBook`, which numbers the `schedules` stream.
mod application;
pub mod domain;
mod infrastructure;

#[cfg(any(test, feature = "testing"))]
pub mod testing;

pub use application::answer_webhook::WebhookRefusal;
pub use application::failure::Failure;
pub use application::ports::{Clock, Ids, Refusal, RunRequest, ScheduleStore, Started, Stored, TurnTrigger};
pub use domain::Request as WebhookRequest;
pub use infrastructure::group::{ScheduleGroup, ScheduleWatchGroup};
pub use infrastructure::schedules::Schedules;
