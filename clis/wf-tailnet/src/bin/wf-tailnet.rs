use wf_kit::cli::{run, Surface};
use wf_kit::help::Hooks;

fn main() {
    run(&Surface { version: env!("CARGO_PKG_VERSION"), commands: wf_tailnet::COMMANDS, help: &[wf_tailnet::HELP], hooks: Hooks::NONE, recorder: None })
}
