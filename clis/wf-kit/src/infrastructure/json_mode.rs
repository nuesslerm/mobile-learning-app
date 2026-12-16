//! The repo-wide `--json` convention (`runJsonAware` in the TS CLI): stdout goes to stderr while the command runs, then
//! one JSON line is printed on stdout, `{"ok":true}` or `{"ok":false,"error":"..."}`. Only `pnpm --filter mla-tamagui run build:editor-bundle` takes this path
//! now; `wf browser` and `wf android` print their own envelope (`device::cli`).
use serde_json::{json, Map, Value};
use std::cell::{Cell, RefCell};
use std::io::{Read, Seek, SeekFrom, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};

static RESULT: std::sync::Mutex<Option<serde_json::Value>> = std::sync::Mutex::new(None);

/// A command's result value, printed beside `ok: true` under `--json` (ignored otherwise).
pub fn set_result(value: serde_json::Value) {
    if let Ok(mut r) = RESULT.lock() {
        *r = Some(value);
    }
}

fn save_descriptor(fd: RawFd) -> std::io::Result<OwnedFd> {
    // A daemon spawned during the redirect must release the caller's pipe on exec.
    let saved = unsafe { libc::fcntl(fd, libc::F_DUPFD_CLOEXEC, 3) };
    if saved < 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(unsafe { OwnedFd::from_raw_fd(saved) })
}

/// Runs `f` with stdout sent to stderr, so a command that streams a long job's output still prints its envelope as the one
/// line on stdout.
pub fn stdout_to_stderr<T>(f: impl FnOnce() -> T) -> T {
    let _ = std::io::stdout().flush();
    // SAFETY: plain fd duplication around `f`; stdout is restored before this returns.
    let Ok(saved) = save_descriptor(1) else { return f() };
    unsafe { libc::dup2(2, 1) };
    let out = f();
    let _ = std::io::stdout().flush();
    unsafe {
        libc::dup2(saved.as_raw_fd(), 1);
    }
    out
}

/// The descriptors of the redirect `begin` set up: the saved stdout and stderr, and the file stderr goes to meanwhile.
struct Redirect {
    saved_out: OwnedFd,
    saved_err: OwnedFd,
    captured: std::fs::File,
}

thread_local! {
    static ARMED: Cell<bool> = const { Cell::new(false) };
    static ACTIVE: RefCell<Option<Redirect>> = const { RefCell::new(None) };
}

/// Called by a command's parse when the line carries `--json`: inside `run`, stdout goes to stderr and stderr is captured
/// from here on, so the envelope is the one thing on stdout. Anywhere else, or a second time, it does nothing.
pub(crate) fn begin() {
    if !ARMED.with(Cell::get) || ACTIVE.with(|a| a.borrow().is_some()) {
        return;
    }
    let Ok(captured) = tempfile::tempfile() else { return };
    // SAFETY: plain fd duplication around the handler; every descriptor is restored before `run` returns.
    let (Ok(saved_out), Ok(saved_err)) = (save_descriptor(1), save_descriptor(2)) else { return };
    unsafe {
        libc::dup2(2, 1);
        libc::dup2(captured.as_raw_fd(), 2);
    }
    ACTIVE.with(|a| *a.borrow_mut() = Some(Redirect { saved_out, saved_err, captured }));
}

/// Runs `f` (the native handler). When its parse met `--json` (`begin`), the output was redirected and the envelope is
/// printed after it, `{"ok":true}` or `{"ok":false,"error":"..."}`; otherwise the handler ran as it would anywhere. Returns
/// the exit code, or None when the handler declined (its output is replayed to the caller untouched).
pub fn run(args: &[String], f: impl FnOnce(&[String]) -> Option<i32>) -> Option<i32> {
    ARMED.with(|a| a.set(true));
    let code = f(args);
    ARMED.with(|a| a.set(false));
    let Some(Redirect { saved_out, saved_err, mut captured }) = ACTIVE.with(|a| a.borrow_mut().take()) else {
        return code;
    };
    let _ = std::io::stdout().flush();
    unsafe {
        libc::dup2(saved_out.as_raw_fd(), 1);
        libc::dup2(saved_err.as_raw_fd(), 2);
    }
    let mut text = String::new();
    let _ = captured.seek(SeekFrom::Start(0));
    let _ = captured.read_to_string(&mut text);
    let code = code?;
    // Progress lines land on stderr, never in the JSON stream.
    eprint!("{text}");
    let result = RESULT.lock().ok().and_then(|mut r| r.take());
    let payload = if code == 0 {
        match result {
            Some(Value::Object(m)) => {
                let mut out = Map::new();
                out.insert("ok".into(), json!(true));
                out.extend(m);
                Value::Object(out)
            }
            Some(other) => json!({ "ok": true, "result": other }),
            None => json!({ "ok": true }),
        }
    } else {
        let error = text.lines().rev().find(|l| !l.trim().is_empty()).map(|l| l.strip_prefix("wf: ").unwrap_or(l).to_string()).unwrap_or_else(|| format!("exit {code}"));
        json!({ "ok": false, "error": error })
    };
    let mut out = std::io::stdout();
    let _ = writeln!(out, "{payload}");
    let _ = out.flush();
    Some(code)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_a_saved_output_descriptor_when_a_child_execs_then_it_cannot_inherit_the_pipe() {
        let out = tempfile::tempfile().unwrap();
        let saved = save_descriptor(out.as_raw_fd()).unwrap();
        let flags = unsafe { libc::fcntl(saved.as_raw_fd(), libc::F_GETFD) };
        assert_eq!(flags & libc::FD_CLOEXEC, libc::FD_CLOEXEC);
        let child = waits::status(std::process::Command::new("/bin/sh")
            .args(["-c", r#"test ! -e "/dev/fd/$1""#, "check-fd", &saved.as_raw_fd().to_string()]), std::time::Duration::from_secs(1800)).unwrap();
        assert!(child.success());
    }
}
