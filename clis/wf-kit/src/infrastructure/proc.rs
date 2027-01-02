//! Child processes and the host: a git query, a command captured under a timeout, the checked-out branch and the host name.
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

pub struct Out {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
    pub timed_out: bool,
}

#[track_caller]
pub fn capture(program: &str, args: &[String], cwd: Option<&Path>, timeout: Option<Duration>) -> Out {
    let span = match program {
        "gh" => Some(crate::infrastructure::performance::external("gh")), "oci" => Some(crate::infrastructure::performance::external("oci")),
        "curl" => Some(crate::infrastructure::performance::external("curl")),
        _ => None,
    };
    let mut cmd = Command::new(program);
    cmd.args(args);
    if let Some(c) = cwd {
        cmd.current_dir(c);
    }
    let out = finish(cmd, timeout);
    if let Some(span) = span {
        span.record("api.outcome", if out.timed_out { "timeout" } else if out.code == 0 { "ok" } else { "error" });
    }
    out
}

/// Runs a command to its end, or to `timeout`, and takes what it printed.
pub fn finish(mut cmd: Command, timeout: Option<Duration>) -> Out {
    cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = match waits::spawn(&mut cmd) {
        Ok(c) => c,
        Err(e) => return Out { code: 1, stdout: String::new(), stderr: e.to_string(), timed_out: false },
    };
    let (mut out_pipe, mut err_pipe) = (child.stdout.take(), child.stderr.take());
    let t_out = std::thread::spawn(move || {
        let mut s = Vec::new();
        if let Some(p) = out_pipe.as_mut() {
            let _ = std::io::Read::read_to_end(p, &mut s);
        }
        s
    });
    let t_err = std::thread::spawn(move || {
        let mut s = Vec::new();
        if let Some(p) = err_pipe.as_mut() {
            let _ = std::io::Read::read_to_end(p, &mut s);
        }
        s
    });
    let started = Instant::now();
    let mut timed_out = false;
    let within = timeout.map_or(Duration::MAX, |t| t.saturating_sub(started.elapsed()));
    let status = match waits::wait_until("the command to exit", within, || child.try_wait().transpose()) {
        Ok(Ok(s)) => Some(s),
        Ok(Err(_)) => None,
        Err(_) => {
            let _ = child.kill();
            timed_out = true;
            child.wait().ok()
        }
    };
    let stdout = String::from_utf8_lossy(&t_out.join().unwrap_or_default()).into_owned();
    let stderr = String::from_utf8_lossy(&t_err.join().unwrap_or_default()).into_owned();
    let code = status.and_then(|s| s.code()).unwrap_or(1);
    Out { code, stdout, stderr, timed_out }
}

pub fn git_out(root: &Path, args: &[&str]) -> Option<String> {
    let o = waits::output(Command::new("git").args(args).current_dir(root).stdin(Stdio::null()).stderr(Stdio::null()), waits::TOOL_DEADLINE).ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).into_owned())
}

pub fn current_branch() -> String {
    waits::output(Command::new("git")
        .args(["rev-parse", "--abbrev-ref", "HEAD"])
        .stdin(Stdio::null()), waits::TOOL_DEADLINE)
        .ok()
        .filter(|o| o.status.success())
        .map_or_else(|| "main".to_string(), |o| String::from_utf8_lossy(&o.stdout).trim().to_string())
}

pub fn hostname() -> String {
    nix::unistd::gethostname().ok().and_then(|name| name.into_string().ok()).unwrap_or_else(|| "localhost".into())
}
