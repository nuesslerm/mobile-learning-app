//! The groups that run and keep a thread (plan section 3): `agent.threads` and the M4 sub-groups `agent.requests`, `agent.queue` and `agent.lifecycle`.
//! The crate owns its port (`ThreadEngine`, double `testing::MemoryThreads`); the composition root gives it the engine, executors, the CLI launcher and MCP address.

mod application;
mod domain;

#[cfg(any(test, feature = "testing"))]
pub mod testing;

pub use application::gateway::{NoGateway, TurnGateway};
pub use application::group::{AgentThreadsGroup, SERVED};
pub use application::lifecycle::AgentLifecycleGroup;
pub use application::port::{Command, Decided, EngineError, Follow, NewThread, Page, RecordedHook, Refused, Subscription, ThreadEngine};
pub use application::queue::AgentQueueGroup;
pub use application::requests::AgentRequestsGroup;
pub use application::runner::{McpEndpoint, Runner};
pub use application::staging::AttachmentStaging;

pub use application::{checkpoint, gateway, group, host, lifecycle, port, queue, refusal, requests, runner, staging, turns};
pub use domain::neutral;
