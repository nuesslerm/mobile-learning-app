//! The fake programs (`scripted-cli`, `fake-hosted`, `fake-devserver`, `fake-model`) run without a build of their own: the process that uses
//! the kit is their host. A fake is a small `sh` script that re-executes the host with `EXEC_TESTKIT_FAKE` naming the fake, and the host
//! hands control to it before it does anything else: a test binary through the `#[test]` that `fake_entry!` declares at its root (libtest runs
//! only that test, its own output goes to /dev/null and the fake gets the real stdout back on descriptor 3), a program of its own (an example)
//! through `fake_host()` as the first line of its `main`.
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

pub(crate) mod devserver;
pub(crate) mod hosted;
pub(crate) mod model;
pub(crate) mod scripted_cli;

/// The fake the host is asked to be.
pub const ROLE_ENV: &str = "EXEC_TESTKIT_FAKE";
/// The path the fake was started as (the script's `$0`): the fakes keep their scripts and logs beside it.
const ARGV0_ENV: &str = "EXEC_TESTKIT_FAKE_ARGV0";
/// Set when the script parked the fake's stdout on descriptor 3 and sent the host's own to /dev/null.
const STDOUT_ENV: &str = "EXEC_TESTKIT_FAKE_STDOUT";
/// The name of the test `fake_entry!` declares, which a test binary is asked to run alone.
pub const ENTRY: &str = "exec_testkit_fake";

/// Whether this process is a program of its own (`fake_host`) rather than a libtest binary.
static PLAIN_HOST: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Role {
    ScriptedCli,
    Hosted,
    Devserver,
    Model,
}

impl Role {
    fn name(self) -> &'static str {
        match self {
            Role::ScriptedCli => "scripted-cli",
            Role::Hosted => "fake-hosted",
            Role::Devserver => "fake-devserver",
            Role::Model => "fake-model",
        }
    }

    fn named(name: &str) -> Option<Role> {
        [Role::ScriptedCli, Role::Hosted, Role::Devserver, Role::Model].into_iter().find(|r| r.name() == name)
    }
}

/// Declares the test through which a test binary acts as the fakes' host: write `exec_testkit::fake_entry!();` once in every test
/// crate that installs a fake (`ScriptedCli`, `HostedClis`, `devserver`, `FakeModel`). In a normal run the test passes at once.
#[macro_export]
macro_rules! fake_entry {
    () => {
        #[test]
        fn exec_testkit_fake() {
            $crate::run_fake_if_asked();
        }
    };
}

/// The first line of the `main` of a program that uses the fakes outside libtest (an example): it becomes their host.
pub fn fake_host() {
    PLAIN_HOST.store(true, Ordering::SeqCst);
    run_fake_if_asked();
}

/// Runs the fake this process was started as, and never returns then; returns at once in any other process.
pub fn run_fake_if_asked() {
    let Some(role) = std::env::var_os(ROLE_ENV) else { return };
    let role = Role::named(&role.to_string_lossy()).unwrap_or_else(|| panic!("{ROLE_ENV}={role:?} names no fake"));
    if std::env::var_os(STDOUT_ENV).is_some() {
        restore_stdout();
    }
    // resolved as `current_exe` resolves a program: a symlink to an installed fake still finds its scripts beside the install
    let started = std::env::var_os(ARGV0_ENV).map(PathBuf::from).or_else(|| std::env::current_exe().ok()).unwrap_or_default();
    let exe = std::fs::canonicalize(&started).unwrap_or(started);
    for name in [ROLE_ENV, ARGV0_ENV, STDOUT_ENV] {
        std::env::remove_var(name);
    }
    let args: Vec<String> = std::env::args().skip_while(|a| a != "--").skip(1).collect();
    let outcome = std::panic::catch_unwind(move || run(role, &exe, args));
    std::process::exit(if outcome.is_ok() { 0 } else { 101 })
}

fn run(role: Role, exe: &Path, args: Vec<String>) {
    match role {
        Role::ScriptedCli => scripted_cli::main(exe, args),
        Role::Hosted => hosted::main(exe, args),
        Role::Devserver => devserver::main(&args),
        Role::Model => model::main(),
    }
}

/// The program a prebuilt copy of the scripted CLI runs (`src/bin/scripted-cli.rs`): it is the scripted CLI under the name it was started as.
pub fn scripted_cli_main() -> ! {
    let exe = std::env::current_exe().unwrap_or_else(|e| panic!("scripted-cli: no path of its own: {e}"));
    scripted_cli::main(&exe, std::env::args().skip(1).collect())
}

fn restore_stdout() {
    extern "C" {
        fn dup2(from: i32, to: i32) -> i32;
        fn close(fd: i32) -> i32;
    }
    // SAFETY: descriptor 3 is the stdout the script parked there; nothing in this process has written to stdout since libtest flushed.
    unsafe {
        if dup2(3, 1) == 1 {
            close(3);
        }
    }
}

/// The arguments a host is started with before the fake's own (after `--`): libtest runs only the entry test, on one thread, uncaptured.
fn host_args(host: &Path) -> Vec<&'static str> {
    if PLAIN_HOST.load(Ordering::SeqCst) {
        Vec::new()
    } else {
        vec!["--exact", host_entry(host), "--nocapture", "--test-threads=1", "-q"]
    }
}

fn shell_quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

/// The script that starts `role` in `host`.
fn script(host: &Path, role: Role, args: &[&str]) -> String {
    let args: Vec<String> = args.iter().map(|a| shell_quoted(a)).collect();
    format!(
        "#!/bin/sh\nexport {ROLE_ENV}={} {ARGV0_ENV}=\"$0\" {STDOUT_ENV}=1\nexec {} {} -- \"$@\" 3>&1 1>/dev/null\n",
        role.name(),
        shell_quoted(&host.display().to_string()),
        args.join(" ")
    )
}

fn host_entry(host: &Path) -> &'static str {
    static TEST_NAME: OnceLock<String> = OnceLock::new();
    TEST_NAME.get_or_init(|| {
        let out = std::process::Command::new(host).args(["--list", ENTRY]).env_clear().output().unwrap_or_else(|e| panic!("{}: {e}", host.display()));
        assert!(out.status.success(), "{}: listing the fake entry test failed", host.display());
        let catalog = String::from_utf8_lossy(&out.stdout);
        let mut entries = catalog.lines().filter_map(|line| line.strip_suffix(": test")).filter(|name| name.rsplit("::").next() == Some(ENTRY));
        let name = entries.next().unwrap_or_else(|| panic!("{} needs one `exec_testkit::fake_entry!();` or a call to `exec_testkit::fake_host()`", host.display()));
        assert!(entries.next().is_none(), "{} declares multiple {ENTRY} tests", host.display());
        name.to_owned()
    })
}

/// The fake `role` as a program file: one script per host and role, shared by every test process of that host and written only when it is missing
/// or differs, so a file that is being executed is never rewritten.
pub(crate) fn program(role: Role) -> &'static Path {
    static PROGRAMS: OnceLock<std::sync::Mutex<Vec<(Role, &'static Path)>>> = OnceLock::new();
    let mut known = PROGRAMS.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, path)) = known.iter().find(|(r, _)| *r == role) {
        return path;
    }
    let host = std::env::current_exe().expect("the host has a path");
    let text = script(&host, role, &host_args(&host));
    let dir = std::env::temp_dir().join("exec-testkit-fakes").join(format!("{:016x}", digest(&text)));
    std::fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
    let path = dir.join(role.name());
    if std::fs::read_to_string(&path).ok().as_deref() != Some(text.as_str()) {
        write_executable(&path, &text);
    }
    let path: &'static Path = Box::leak(path.into_boxed_path());
    known.push((role, path));
    path
}

fn digest(text: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut hasher);
    hasher.finish()
}

/// Written beside and renamed into place, so a process that starts it sees the whole script or the old one.
fn write_executable(path: &Path, text: &str) {
    use std::os::unix::fs::PermissionsExt;
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    std::fs::write(&tmp, text).unwrap_or_else(|e| panic!("{}: {e}", tmp.display()));
    std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755)).unwrap_or_else(|e| panic!("{}: {e}", tmp.display()));
    std::fs::rename(&tmp, path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
}

/// The program `named` (a prebuilt one, by `EXEC_TESTKIT_CLI`) when it is set, else the fake `role` this process hosts.
pub(crate) fn resolve(named: Option<OsString>, env: &str, role: Role) -> PathBuf {
    match named {
        Some(path) => {
            let path = PathBuf::from(path);
            assert!(path.is_file(), "{env}={} is no file", path.display());
            path
        }
        None => program(role).to_path_buf(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_a_host_path_with_a_quote_when_the_script_is_written_then_the_shell_reads_the_path_back_whole() {
        // Given a host whose path holds a space and a single quote
        let host = Path::new("/tmp/it's a host");
        // When its script is written, Then the path is one quoted word and the fake's arguments follow `--`
        let text = script(host, Role::Devserver, &["--exact", "cli::exec_testkit_fake"]);
        assert!(text.contains("exec '/tmp/it'\\''s a host' "), "{text}");
        assert!(text.contains(" -- \"$@\" 3>&1 1>/dev/null"), "{text}");
        assert!(text.contains("EXEC_TESTKIT_FAKE=fake-devserver"), "{text}");
    }

    #[test]
    fn given_a_prebuilt_program_named_or_not_when_resolved_then_the_named_one_is_used_and_none_is_the_hosted_fake() {
        // Given a file standing for a prebuilt program
        let dir = tempfile::tempdir().unwrap();
        let prebuilt = dir.path().join("scripted-cli");
        std::fs::write(&prebuilt, "").unwrap();
        // When EXEC_TESTKIT_CLI names it, Then it is the program
        assert_eq!(resolve(Some(prebuilt.clone().into_os_string()), "EXEC_TESTKIT_CLI", Role::ScriptedCli), prebuilt);
        // And when it names nothing, the program is this binary's own fake
        assert_eq!(resolve(None, "EXEC_TESTKIT_CLI", Role::ScriptedCli).file_name().unwrap(), "scripted-cli");
        // And a name that is no file stops the run saying which variable
        let stopped = std::panic::catch_unwind(|| resolve(Some(dir.path().join("missing").into_os_string()), "EXEC_TESTKIT_CLI", Role::ScriptedCli)).unwrap_err();
        assert!(stopped.downcast_ref::<String>().is_some_and(|message| message.contains("EXEC_TESTKIT_CLI=") && message.contains("is no file")));
    }
}
