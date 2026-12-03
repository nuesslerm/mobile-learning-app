//! The `attachments` group of the agent API (`libraries/agent-api/agent-api-attachments`). `ports` are what it stands on (the blob store on the
//! service volume, the clock, fresh ids); `service::Attachments` is the use cases, among them writing an attachment into a workspace through
//! the executor that owns it; `group` answers the methods.
mod application;

#[cfg(any(test, feature = "testing"))]
pub mod testing;

pub use application::group::{AttachmentsGroup, SERVED};
pub use application::ports::{BlobStore, Clock, Ids, Put, Refusal};
pub use application::service::Attachments;

pub use application::{group, ports, service};
