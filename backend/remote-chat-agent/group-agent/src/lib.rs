//! The groups that run and keep a thread (plan section 3): `agent.threads` and the M4 sub-groups `agent.requests`, `agent.queue` and `agent.lifecycle`.
//! The crate owns its port (`ThreadEngine`, double `testing::MemoryThreads`); the composition root gives it the engine, executors, the CLI launcher and MCP address.

mod application;
mod domain;
mod infrastructure;

#[cfg(any(test, feature = "testing"))]
pub mod testing;

pub use application::ports::engine::{Command, Decided, EngineError, Follow, NewThread, Page, RecordedHook, Refused, Subscription, ThreadEngine};
pub use application::ports::gateway::{NoGateway, TurnGateway};
pub use application::ports::staging::AttachmentStaging;
pub use application::ports::McpEndpoint;
pub use application::refusal::Refusal;
pub use domain::neutral;
pub use infrastructure::lifecycle::AgentLifecycleGroup;
pub use infrastructure::queue::AgentQueueGroup;
pub use infrastructure::requests::AgentRequestsGroup;
pub use infrastructure::runner::Runner;
pub use infrastructure::threads::{AgentThreadsGroup, SERVED};
pub use infrastructure::{host, lifecycle, queue, requests};
