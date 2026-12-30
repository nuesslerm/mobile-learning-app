//! The CI host. Only this package, the workflows and their actions name it: every other package asks here.
mod infrastructure;

pub use infrastructure::host::{Host, Thread};
pub use infrastructure::{artifacts, job};
