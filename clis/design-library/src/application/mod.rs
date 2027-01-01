//! The use cases of the design library. [`Design`] runs each: it draws and reads through the two ports, and knows neither
//! Figma nor a browser.
pub mod capture;
pub mod check_screen;
pub mod compare_app;
pub mod coverage;
pub mod draw;
pub mod draw_app;
pub mod fidelity;
pub mod judge_app;
pub mod pack;
mod pairs;
pub mod ports;
pub mod publish;
pub mod stale;

use ports::{Canvas, Showcase};
use std::rc::Rc;

/// What every use case of the library works on: the canvas, and the showcase the drawings come from.
pub struct Design {
    pub canvas: Rc<dyn Canvas>,
    pub showcase: Rc<dyn Showcase>,
}

/// Why a use case stopped, and what its caller does next.
pub struct Failure {
    pub error: String,
    pub next: &'static str,
}

pub(crate) fn failed(error: impl Into<String>, next: &'static str) -> Failure {
    Failure { error: error.into(), next }
}
