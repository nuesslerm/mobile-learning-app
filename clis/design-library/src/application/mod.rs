//! The use cases of the design library. Each draws and reads through the two ports, and knows neither Figma nor a browser.
pub mod capture;
pub mod check_screen;
pub mod coverage;
pub mod draw;
pub mod fidelity;
pub mod pack;
pub mod ports;
pub mod publish;
pub mod stale;

/// Why a use case stopped, and what its caller does next.
pub struct Failure {
    pub error: String,
    pub next: &'static str,
}

pub fn failed(error: impl Into<String>, next: &'static str) -> Failure {
    Failure { error: error.into(), next }
}
