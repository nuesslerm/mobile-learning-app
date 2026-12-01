//! Parse CI logs and render reports from in-memory data.
mod formatting;
pub mod insights;
pub mod sections;

pub use formatting::{cell, epoch_of, html};
