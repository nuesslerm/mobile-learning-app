//! Shared measurement contracts. The application supplies clocks and sensitive values.
pub mod domain;
pub use domain::{
    metrics::{MetricsSink, Reading},
    model, redact,
};
