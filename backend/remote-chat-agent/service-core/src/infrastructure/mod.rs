//! The front doors of the use cases, and the adapters of the ports the groups of `rca-group-*` ask for: the capability groups this service
//! registers on the agent API (`rca-agent-core`), the one-shot runs, the voice edits, and the thread engine behind `agent.threads`. The
//! composition root (`rca-service`) builds and registers them; the groups of the other crates are named here so it has one place to take them from.

pub mod activity;
pub mod ask;
pub mod ask_threads;
pub mod edits;
pub mod engine_threads;
pub mod notifications;
pub mod panes;
pub mod problems;
pub mod runs;
pub mod runs_group;
pub mod schedule_trigger;
pub mod service;
mod attachment_staging;
mod engine_lifecycle;
mod memory_panes;
#[cfg(test)]
mod contract;
#[cfg(test)]
mod engine_contract;
#[cfg(test)]
mod engine_groups;

pub use activity::ActivityGroup;
pub use ask_threads::ThreadAsk;
pub use attachment_staging::StagesAttachments;
pub use engine_threads::EngineThreads;
pub use memory_panes::MemoryPanes;
pub use notifications::{Notifications, NotificationsGroup};
pub use panes::{Panes, PanesGroup};
pub use runs::OneShotRuns;
pub use runs_group::RunsGroup;
pub use service::ServiceGroup;
pub use rca_group_attachments::{Attachments, AttachmentsGroup, BlobStore, Clock as AttachmentClock, Ids as AttachmentIds, Put as BlobPut};
pub use rca_group_catalog::{CatalogGroup, Clock as CatalogClock, Speech as CatalogSpeech};
pub use rca_group_git::GitGroup;
pub use rca_group_hosted::{ExecutorCredentials, HostCredentials, HostedAuthGroup, HostedCloneGroup, HostedIssueGroup, HostedProjectGroup, HostedPrGroup};
pub use rca_group_browser::BrowserGroup;
pub use rca_group_preview::{Clock as PreviewClock, Ids as PreviewIds, PreviewGroup, PreviewSessionGroup, PreviewWatchGroup, Previews};
pub use rca_group_schedules::{Clock as ScheduleClock, Ids as ScheduleIds, ScheduleGroup, ScheduleStore, ScheduleWatchGroup, Schedules, Stored as StoredSchedule, WebhookRefusal, WebhookRequest};
pub use agent_api_terminal::{SleepingWorkspace, SleptTerminal};
pub use rca_group_terminal::{MemorySleep, SleepStore, TerminalGroup};
pub use schedule_trigger::ThreadsTrigger;
pub use rca_group_workspace::{FilesEditGroup, FilesGroup, WorkspaceGroup, WorktreesGroup};
pub use rca_group_state::{KEEP as STATE_EVENTS_KEPT, StateGroup, StateHub, StateStore, StateWatchGroup};
