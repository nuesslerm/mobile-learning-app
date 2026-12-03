//! The Android harness: `wf android` (adb, the on-device UI server, the SDK emulator of CI) and the `Device` and
//! `Platform` of an Android device. It builds on `harness-core`.

mod infrastructure;

pub use infrastructure::help_table::HELP;

/// The unit tests that read help text register this crate's table, once per test process.
#[cfg(test)]
pub(crate) fn register_help() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| wf_kit::help::register(&[HELP], harness_core::device::cli::help_hooks()));
}

pub use infrastructure::{android, android_emulator, driver};
