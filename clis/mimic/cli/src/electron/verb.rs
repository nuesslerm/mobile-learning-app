use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use wf_kit::args::{parse_spec, Positional, Spec};

use super::{fail, finish};

const PREPARE: Spec = Spec {
    positional: Positional::Exactly(1),
    values: &["app"],
    ..Spec::NONE
};
const RUN: Spec = Spec {
    positional: Positional::Exactly(3),
    values: &["set", "listener", "account-listener", "out", "prepare-js", "record-set", "mask", "reply-path", "settle-ms", "journey-driver", "startup-link"],
    flags: &["publish", "offscreen", "transparent"],
    ..Spec::NONE
};

pub(super) fn run(profile: &str, args: &[String]) -> Option<i32> {
    let (profile, patch, offscreen_errors, bridge) = match profile {
        "conductor" => (
            include_str!("../conductor/profile.py"),
            include_str!("../conductor/patch.cjs"),
            include_str!("../conductor/offscreen-errors.cjs"),
            include_str!("../conductor/native.py"),
        ),
        _ => return None,
    };
    let (verb, rest) = args.split_first()?;
    let spec = match verb.as_str() {
        "prepare" => &PREPARE,
        "run" => &RUN,
        _ => return None,
    };
    parse_spec(rest, spec)?;
    let executable = std::env::current_exe().ok()?;
    let sibling = executable.with_file_name("wf");
    let wf = if sibling.is_file() { sibling } else { PathBuf::from("wf") };
    let error = crate::child_env::command("python3")
        .args(["-c", include_str!("launcher.py")])
        .arg(wf)
        .arg(executable)
        .args([profile, patch, offscreen_errors, bridge])
        .env("WF_MIMIC_PF_LEASE_SOURCE", include_str!("pf_lease.py"))
        .args(args)
        .exec();
    finish("mimic-conductor/1", Err(fail(error.to_string(), "install Python 3.11 or later")))
}
