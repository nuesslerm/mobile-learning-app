//! What builds and tests this repository. Only this package and what configures the tools name them: every other package asks here.
mod domain;
mod infrastructure;

pub use domain::packages_lock::linked_dirs;
pub use infrastructure::{compiler, packages, pins, suite_runner};
