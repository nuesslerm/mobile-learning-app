use wf_kit::cli::{run, Surface};
use wf_kit::help::Hooks;

fn main() {
    run(&Surface { version: env!("CARGO_PKG_VERSION"), commands: ci_database::COMMANDS, help: &[ci_database::HELP], hooks: Hooks::NONE, recorder: None })
}
