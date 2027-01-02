//! The design library: `wf design` draws the skin showcase on a canvas (Figma today) and checks what was drawn against
//! the app. The canvas and the showcase are ports (`application::ports`); `di` holds the command table `wf` mounts.
mod api;
mod application;
mod di;
mod domain;
mod infrastructure;

#[cfg(any(test, feature = "testing"))]
pub mod testing;

pub use api::help_table::HELP;
pub use di::COMMANDS;

/// The unit tests that read help text register this crate's table, once per test process.
#[cfg(test)]
pub(crate) fn register_help() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| wf_kit::help::register(&[HELP], wf_kit::help::Hooks::NONE));
}
