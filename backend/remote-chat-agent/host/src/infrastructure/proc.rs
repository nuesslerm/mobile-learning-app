//! Running a command to completion with its output captured, the shape of `lib/shell.ts`'s `execFile` wrapper: a failure carries
//! the command line, stdout and stderr, and the output is capped at 4 MB.

pub use remote_chat_agent_core::application::ports::{ExecError, Output};
use remote_chat_agent_core::application::ports::Commands;
use async_trait::async_trait;
use std::path::Path;
use std::process::{ExitStatus, Stdio};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::process::{Child, Command};
use tokio::task::JoinHandle;

const MAX_BUFFER: usize = 4 * 1024 * 1024;

/// At most `MAX_BUFFER` bytes of the pipe and whether there was more; the rest is read and dropped so the child never blocks on a
/// full pipe.
async fn capped(mut pipe: impl AsyncRead + Unpin) -> (Vec<u8>, bool) {
    let mut bytes = Vec::new();
    let _ = (&mut pipe).take(MAX_BUFFER as u64 + 1).read_to_end(&mut bytes).await;
    let over = bytes.len() > MAX_BUFFER;
    bytes.truncate(MAX_BUFFER);
    let _ = tokio::io::copy(&mut pipe, &mut tokio::io::sink()).await;
    (bytes, over)
}

/// The programs on this machine.
pub struct System;

#[async_trait]
impl Commands for System {
    async fn run(&self, program: &str, args: &[&str], cwd: Option<&Path>, timeout: Option<Duration>) -> Result<Output, ExecError> {
        run(program, args, cwd, timeout).await
    }
}

async fn run(file: &str, args: &[&str], cwd: Option<&Path>, timeout: Option<Duration>) -> Result<Output, ExecError> {
    let mut command = Command::new(file);
    command.args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).kill_on_drop(true);
    if let Some(dir) = cwd {
        command.current_dir(dir);
    }
    let ended = waits::run_async(&mut command, |child| follow(child, timeout)).await.map_err(|e| ExecError::not_started(file, &e.kind().to_string()))?;
    let (out, err) = (String::from_utf8_lossy(&ended.stdout.0).into_owned(), String::from_utf8_lossy(&ended.stderr.0).into_owned());
    match ended.status {
        None => Err(ExecError::timed_out(file, args, out, err)),
        Some(_) if ended.stdout.1 || ended.stderr.1 => Err(ExecError { message: "stdout maxBuffer length exceeded".into(), stdout: out, stderr: err }),
        Some(Ok(status)) if status.success() => Ok(Output { stdout: out }),
        Some(_) => Err(ExecError::failed(file, args, out, err)),
    }
}

/// How a child ended (`None` when it was killed at its deadline) and what `capped` kept of its output.
struct Ended {
    status: Option<std::io::Result<ExitStatus>>,
    stdout: (Vec<u8>, bool),
    stderr: (Vec<u8>, bool),
}

async fn follow(mut child: Child, timeout: Option<Duration>) -> (Ended, Option<ExitStatus>) {
    let stdout = child.stdout.take().map(|pipe| tokio::spawn(capped(pipe)));
    let stderr = child.stderr.take().map(|pipe| tokio::spawn(capped(pipe)));
    let status = match timeout {
        Some(limit) => tokio::time::timeout(limit, child.wait()).await.ok(),
        None => Some(child.wait().await),
    };
    if status.is_none() {
        let _ = child.kill().await;
    }
    let exit = status.as_ref().and_then(|status| status.as_ref().ok()).copied();
    (Ended { status, stdout: kept(stdout).await, stderr: kept(stderr).await }, exit)
}

async fn kept(reading: Option<JoinHandle<(Vec<u8>, bool)>>) -> (Vec<u8>, bool) {
    match reading {
        Some(task) => task.await.unwrap_or_default(),
        None => Default::default(),
    }
}
