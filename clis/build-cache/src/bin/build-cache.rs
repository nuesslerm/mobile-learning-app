use wf_kit::cli::{run, Surface};
use wf_kit::help::Hooks;

fn main() {
    run(&Surface { version: env!("CARGO_PKG_VERSION"), commands: build_cache::COMMANDS, help: &[build_cache::HELP], hooks: Hooks::NONE, recorder: None })
}
