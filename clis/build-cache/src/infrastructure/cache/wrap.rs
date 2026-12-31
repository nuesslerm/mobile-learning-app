//! `wf cache compiler -- <command>`: run a command whose Rust compiles come from the shared store. The loopback server starts before the
//! command and stops after it, its stats go to stderr, and the command's exit code is the verb's.
use super::{Layers, Scope, Shim};
use std::process::{Command, Stdio};

pub fn run(rest: &[String]) -> Option<i32> {
    let argv: Vec<&String> = rest.iter().skip_while(|a| a.as_str() == "--").collect();
    let Some((program, args)) = argv.split_first() else {
        wf_kit::wf_err!("wf cache compiler: a command to run, e.g. `wf cache compiler -- cargo test`");
        return Some(2);
    };
    let root = wf_kit::root::repo_root();
    let shim = match Shim::start_with(&root, Scope::Tree, Layers { targets: false, compiler: true }) {
        Ok(shim) => shim,
        Err(why) => { wf_kit::wf_err!("wf cache compiler: {why}"); return Some(1); }
    };
    let status = waits::status(Command::new(program.as_str()).args(args.iter().map(|a| a.as_str())).envs(super::env_of(&shim)).stdin(Stdio::inherit()), std::time::Duration::from_secs(1800));
    let code = match status {
        Ok(status) => status.code().unwrap_or(1),
        Err(error) => {
            wf_kit::wf_err!("wf cache compiler: {program} did not start: {error}");
            1
        }
    };
    Some(super::finish(shim, code))
}
