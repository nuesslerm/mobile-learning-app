//! `wf cache nx -- <command>` and `wf cache sccache -- <command>`: run a command with one cache layer served from the bucket, the way
//! `wf ci run` runs Nx. The loopback server starts before the command and stops after it, its stats go to stderr, and the
//! command's exit code is the verb's, so a measurement step can time a build through it (a workflow step).
use super::{Layers, Scope, Shim};
use std::process::{Command, Stdio};

pub fn run(verb: &str, rest: &[String], layers: Layers) -> Option<i32> {
    let argv: Vec<&String> = rest.iter().skip_while(|a| a.as_str() == "--").collect();
    let Some((program, args)) = argv.split_first() else {
        wf_kit::wf_err!("wf cache {verb}: a command to run, e.g. `wf cache {verb} -- cargo test`");
        return Some(2);
    };
    let root = wf_kit::root::repo_root();
    let shim = match Shim::start_with(&root, Scope::Tree, layers) {
        Ok(shim) => shim,
        Err(why) => { wf_kit::wf_err!("wf cache {verb}: {why}"); return Some(1); }
    };
    let status = waits::status(Command::new(program.as_str()).args(args.iter().map(|a| a.as_str())).envs(super::env_of(&shim)).stdin(Stdio::inherit()), std::time::Duration::from_secs(1800));
    let code = match status {
        Ok(status) => status.code().unwrap_or(1),
        Err(error) => {
            wf_kit::wf_err!("wf cache {verb}: {program} did not start: {error}");
            1
        }
    };
    Some(super::finish(shim, code))
}
