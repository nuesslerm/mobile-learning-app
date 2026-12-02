//! Parse CI logs and render reports from in-memory data.

mod domain;

pub use domain::formatting::{cell, epoch_of, html};

pub use domain::{insights, sections};
