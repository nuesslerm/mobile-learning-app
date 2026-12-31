use wf_kit::cli::{run, Handler, Surface};

// A capture drives a browser session, and the daemon behind it starts again through this executable.
const COMMANDS: &[(&str, Handler)] = &[wf_design::COMMANDS[0], ("browser", harness_browser::browser::run), ("browser-daemon", harness_browser::browser_daemon::run)];

fn main() {
    run(&Surface { version: env!("CARGO_PKG_VERSION"), commands: COMMANDS, help: &[wf_design::HELP, harness_browser::HELP], hooks: harness_core::device::cli::help_hooks(), recorder: None })
}
