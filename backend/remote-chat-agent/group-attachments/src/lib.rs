//! The `attachments` group of the agent API (`libraries/agent-api/agent-api-attachments`). `application::ports` are what it stands on (the blob
//! store on the service volume, the clock, fresh ids); each method is a use case, among them writing an attachment into a workspace through the
//! executor that owns it; `infrastructure::group` answers the methods.
mod application;
mod infrastructure;

#[cfg(any(test, feature = "testing"))]
pub mod testing;

pub use infrastructure::group::{Attachments, AttachmentsGroup, SERVED};
pub use application::ports::{BlobStore, Clock, Ids, Put, Refusal};
pub use application::stage_attachments::StageAttachments;

