use wf_kit::cli::{run, Surface};
use wf_kit::help::Hooks;

fn main() {
    run(&Surface { version: env!("CARGO_PKG_VERSION"), commands: wf_run::COMMANDS, help: &[wf_run::HELP], hooks: Hooks::NONE, recorder: None })
}
