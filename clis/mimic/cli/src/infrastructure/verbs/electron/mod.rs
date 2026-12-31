use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use wf_kit::args::{parse_spec, Positional, Spec};

use super::{fail, finish};

pub(super) const PF_LEASE_SOURCE: &str = include_str!("pf_lease.py");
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
            include_str!("../../conductor/profile.py"),
            include_str!("../../conductor/patch.cjs"),
            include_str!("../../conductor/offscreen-errors.cjs"),
            include_str!("../../conductor/native.py"),
        ),
        _ => return None,
    };
    let (verb, rest) = args.split_first()?;
    let spec = match verb.as_str() {
        "setup-transparent" => return setup_transparent(rest),
        "prepare" => &PREPARE,
        "run" => &RUN,
        _ => return None,
    };
    parse_spec(rest, spec)?;
    let executable = std::env::current_exe().ok()?;
    let sibling = executable.with_file_name("wf");
    let wf = if sibling.is_file() { sibling } else { PathBuf::from("wf") };
    let archiver = toolchain::packages::published("@electron/asar@4.3.4");
    let archiver: Vec<_> = std::iter::once(archiver.get_program()).chain(archiver.get_args()).map(|word| word.to_string_lossy()).collect();
    let error = crate::infrastructure::child_env::command("python3")
        .args(["-c", include_str!("launcher.py")])
        .arg(wf)
        .arg(executable)
        .args([profile, patch, offscreen_errors, bridge])
        .env("WF_MIMIC_PF_LEASE_SOURCE", PF_LEASE_SOURCE)
        .env("WF_MIMIC_ARCHIVER", serde_json::json!(archiver).to_string())
        .args(args)
        .exec();
    finish("mimic-conductor/1", Err(fail(error.to_string(), "install Python 3.11 or later")))
}

fn setup_transparent(args: &[String]) -> Option<i32> {
    let noninteractive = match args {
        [] => false,
        [arg] if arg == "--noninteractive" => true,
        _ => return None,
    };
    let schema = "mimic-conductor-setup-transparent/1";
    if !cfg!(target_os = "macos") {
        return finish(schema, Err(fail("transparent mode requires macOS", "run setup on the macOS host")));
    }
    eprintln!("Mimic proxy permissions for your macOS account");
    eprintln!("  Transparent desktop proxy");
    eprintln!("    Creates a temporary loopback alias and a PF redirect between local TCP ports.");
    eprintln!("    Removes the alias and redirect when the lease ends.");
    eprintln!("One administrator prompt installs the root-owned helper and its exact passwordless sudo rule.");
    let mut sudo = std::process::Command::new("/usr/bin/sudo");
    if noninteractive {
        sudo.arg("-n");
    }
    let status = waits::status(sudo
        .args(["/usr/bin/python3", "-I", "-c", PF_LEASE_SOURCE, "--install", PF_LEASE_SOURCE]), std::time::Duration::from_secs(1800));
    match status {
        Ok(status) if status.success() => Some(0),
        Ok(status) => finish(schema, Err(fail(format!("loopback helper setup failed ({status})"), "check sudo and the installer diagnostics"))),
        Err(error) => finish(schema, Err(fail(error.to_string(), "check macOS sudo availability"))),
    }
}
