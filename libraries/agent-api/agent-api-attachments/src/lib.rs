//! The `attachments` group of the agent API (`docs/plans/rca-parity/plan.md`, section 2): a file a person sends with a message. The service keeps
//! the bytes on its own volume under an id the caller names or the service mints (`upload.put`), reads them back in chunks (`attachment.get`),
//! drops them (`attachment.delete`), and places them into a workspace through the executor that owns it (`attachment.stage`, whose executor
//! action is `put_blob`). `turn.start` names attachments by these ids. Neutral names: snake_case fields, times in milliseconds since the epoch.

mod domain;
#[cfg(any(test, feature = "testing"))]
pub mod testing;

pub use domain::types::*;
