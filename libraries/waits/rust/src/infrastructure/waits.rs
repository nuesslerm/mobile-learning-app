use std::fmt;
#[cfg(feature = "tokio-process")]
use std::future::Future;
use std::net::{TcpStream, ToSocketAddrs};
use std::panic::Location;
use std::path::Path;
use std::process::{Child, Command, ExitStatus};
use std::time::{Duration, Instant};
#[cfg(feature = "tokio-process")]
use tracing::Instrument;

const FIRST_POLL: Duration = Duration::from_millis(1);
const LONGEST_POLL: Duration = Duration::from_millis(50);

/// Ample for a program that answers and ends, such as `git` or `lsof`: only one that hangs reaches it. A caller whose program works longer names its own deadline.
pub const TOOL_DEADLINE: Duration = Duration::from_secs(600);
/// Ample for a service that is there to accept a connection.
pub const CONNECT_DEADLINE: Duration = Duration::from_secs(30);

/// An event that did not happen by its deadline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Missed {
    pub what: String,
    pub within: Duration,
}

impl fmt::Display for Missed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} did not happen within {} ms", self.what, self.within.as_millis())
    }
}

impl std::error::Error for Missed {}

fn next_poll(poll: Duration) -> Duration {
    (poll * 2).min(LONGEST_POLL)
}

/// Blocks until `probe` reports the event (`Some`) or `within` has passed.
pub fn wait_until<T>(what: &str, within: Duration, mut probe: impl FnMut() -> Option<T>) -> Result<T, Missed> {
    let start = Instant::now();
    let mut poll = FIRST_POLL;
    loop {
        if let Some(found) = probe() {
            return Ok(found);
        }
        let left = within.saturating_sub(start.elapsed());
        if left.is_zero() {
            return Err(Missed { what: what.to_string(), within });
        }
        std::thread::sleep(poll.min(left));
        poll = next_poll(poll);
    }
}

/// The span of a child process. It names the program and never its arguments, which may hold a secret.
fn process_span(kind: &str, command: &Command, caller: &Location<'_>) -> tracing::Span {
    let program = Path::new(command.get_program()).file_name().unwrap_or_default().to_string_lossy();
    tracing::info_span!("process", otel.name = %format!("process.{kind}.{program}"), caller.file = caller.file(), caller.line = caller.line(), api.outcome = "error", process.exit_code = tracing::field::Empty)
}

fn record_exit(span: &tracing::Span, status: ExitStatus) {
    if let Some(code) = status.code() {
        span.record("process.exit_code", code);
    }
    if status.success() {
        span.record("api.outcome", "ok");
    }
}

/// Starts `command` like `Command::spawn`, for a child the caller itself follows and ends; the span covers the start.
#[track_caller]
pub fn spawn(command: &mut Command) -> std::io::Result<Child> {
    let span = process_span("start", command, Location::caller()).entered();
    let child = command.spawn()?;
    span.record("api.outcome", "ok");
    Ok(child)
}

/// Opens a connection to the first of `to`'s addresses that answers, or fails once `within` has passed.
#[track_caller]
pub fn connect(to: impl ToSocketAddrs, within: Duration) -> std::io::Result<TcpStream> {
    use std::io::{Error, ErrorKind};
    let caller = Location::caller();
    let span = tracing::info_span!("socket.connect", network.peer.address = tracing::field::Empty, caller.file = caller.file(), caller.line = caller.line(), api.outcome = "error").entered();
    let start = Instant::now();
    let mut last = Error::new(ErrorKind::InvalidInput, "the name has no address");
    for address in to.to_socket_addrs()? {
        span.record("network.peer.address", tracing::field::display(address));
        let left = within.saturating_sub(start.elapsed());
        if left.is_zero() {
            return Err(Error::new(ErrorKind::TimedOut, Missed { what: "the connection".to_string(), within }));
        }
        match TcpStream::connect_timeout(&address, left) {
            Ok(stream) => {
                span.record("api.outcome", "ok");
                return Ok(stream);
            }
            Err(error) => last = error,
        }
    }
    Err(last)
}

/// Runs `command` to completion like `Command::output` (stdin closed, stdout and stderr always captured), but kills the child and fails with `TimedOut` once `within` has passed.
#[track_caller]
pub fn output(command: &mut Command, within: Duration) -> std::io::Result<std::process::Output> {
    output_with_input(command, None, within)
}

/// `output` for a child that reads `input` from its stdin (closed after the last byte; `None` closes it at once). The input is written beside the
/// reading of the child's streams, so neither a large input nor a large output stalls the child.
#[track_caller]
pub fn output_with_input(command: &mut Command, input: Option<&[u8]>, within: Duration) -> std::io::Result<std::process::Output> {
    use std::io::{Error, ErrorKind, Read, Write};
    use std::process::Stdio;
    let span = process_span("run", command, Location::caller()).entered();
    let spawned = command.stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() }).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn();
    let mut child = spawned?;
    if let (Some(bytes), Some(mut pipe)) = (input.map(<[u8]>::to_vec), child.stdin.take()) {
        std::thread::spawn(move || {
            let _ = pipe.write_all(&bytes);
        });
    }
    fn drain<R: Read + Send + 'static>(pipe: Option<R>) -> std::thread::JoinHandle<Vec<u8>> {
        std::thread::spawn(move || {
            let mut bytes = Vec::new();
            if let Some(mut pipe) = pipe {
                let _ = pipe.read_to_end(&mut bytes);
            }
            bytes
        })
    }
    let (out, err) = (drain(child.stdout.take()), drain(child.stderr.take()));
    let waited = wait_until("the child to exit", within, || child.try_wait().transpose());
    let status = match waited {
        Ok(status) => status?,
        Err(missed) => {
            let _ = child.kill();
            let _ = child.wait();
            return Err(Error::new(ErrorKind::TimedOut, missed));
        }
    };
    record_exit(&span, status);
    Ok(std::process::Output { status, stdout: out.join().unwrap_or_default(), stderr: err.join().unwrap_or_default() })
}

/// Runs `command` with inherited stdio like `Command::status`, but kills the child and fails with `TimedOut` after `within`.
#[track_caller]
pub fn status(command: &mut Command, within: Duration) -> std::io::Result<ExitStatus> {
    let span = process_span("run", command, Location::caller()).entered();
    let mut child = command.spawn()?;
    match wait_until("the child to exit", within, || child.try_wait().transpose()) {
        Ok(status) => {
            let status = status?;
            record_exit(&span, status);
            Ok(status)
        }
        Err(missed) => {
            let _ = child.kill();
            let _ = child.wait();
            Err(std::io::Error::new(std::io::ErrorKind::TimedOut, missed))
        }
    }
}

/// Lets `duration` pass on purpose because the duration is the behaviour itself: how long a synthetic touch is held, the
/// spacing of gesture frames, a frame-rate cap, a simulated latency. Never a stand-in for an event: what is waited *for* uses
/// `wait_until`. `what` names the pacing, so a reader sees why the time passes.
pub fn pace(what: &str, duration: Duration) {
    let _ = what;
    std::thread::sleep(duration);
}

/// `500ms`, `30s`, `2m`, `1h` or a bare number of seconds; anything else is `None`.
pub fn parse_duration(text: &str) -> Option<Duration> {
    let (number, unit) = text.find(|c: char| !c.is_ascii_digit()).map_or((text, "s"), |at| text.split_at(at));
    let n: u64 = number.parse().ok()?;
    match unit {
        "ms" => Some(Duration::from_millis(n)),
        "s" => Some(Duration::from_secs(n)),
        "m" => Some(Duration::from_secs(n * 60)),
        "h" => Some(Duration::from_secs(n * 3600)),
        _ => None,
    }
}

/// How a retried operation spaces its attempts: the pause doubles from `first` up to `longest`, for at most `attempts`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Backoff {
    pub first: Duration,
    pub longest: Duration,
    pub attempts: u32,
}

/// The last error of an operation that failed on every attempt.
#[derive(Debug)]
pub struct Exhausted<E> {
    pub what: String,
    pub attempts: u32,
    pub last: E,
}

impl<E: fmt::Display> fmt::Display for Exhausted<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} failed {} times, last: {}", self.what, self.attempts, self.last)
    }
}

impl<E: fmt::Debug + fmt::Display> std::error::Error for Exhausted<E> {}

/// Runs `attempt` until it succeeds or the policy's attempts are spent.
pub fn retry<T, E>(what: &str, policy: Backoff, mut attempt: impl FnMut() -> Result<T, E>) -> Result<T, Exhausted<E>> {
    let mut pause = policy.first;
    let mut tried = 0;
    loop {
        tried += 1;
        match attempt() {
            Ok(value) => return Ok(value),
            Err(last) if tried >= policy.attempts.max(1) => return Err(Exhausted { what: what.to_string(), attempts: tried, last }),
            Err(_) => {
                std::thread::sleep(pause);
                pause = (pause * 2).min(policy.longest);
            }
        }
    }
}

/// `spawn` for a tokio child: one the caller follows and ends itself, however long it lives.
#[cfg(feature = "tokio-process")]
#[track_caller]
pub fn spawn_async(command: &mut tokio::process::Command) -> std::io::Result<tokio::process::Child> {
    let span = process_span("start", command.as_std(), Location::caller()).entered();
    let child = command.spawn()?;
    span.record("api.outcome", "ok");
    Ok(child)
}

/// Starts `command` and hands the child to `follow`, which reads it and ends it its own way. The span covers all of that; the exit status `follow`
/// saw, if any, says how it ended.
#[cfg(feature = "tokio-process")]
#[track_caller]
pub fn run_async<T, F: Future<Output = (T, Option<ExitStatus>)>>(command: &mut tokio::process::Command, follow: impl FnOnce(tokio::process::Child) -> F) -> impl Future<Output = std::io::Result<T>> {
    let span = process_span("run", command.as_std(), Location::caller());
    let started = span.in_scope(|| command.spawn());
    async move {
        let (answer, status) = follow(started?).instrument(span.clone()).await;
        if let Some(status) = status {
            record_exit(&span, status);
        }
        Ok(answer)
    }
}

/// `output` for a tokio child: stdin closed, stdout and stderr captured, killed with `TimedOut` once `within` has passed or the caller goes away.
#[cfg(feature = "tokio-process")]
#[track_caller]
pub fn output_async(command: &mut tokio::process::Command, within: Duration) -> impl Future<Output = std::io::Result<std::process::Output>> {
    use std::io::{Error, ErrorKind};
    use std::process::Stdio;
    command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).kill_on_drop(true);
    let run = run_async(command, move |child| async move {
        let ended = tokio::time::timeout(within, child.wait_with_output()).await;
        let output = ended.unwrap_or_else(|_| Err(Error::new(ErrorKind::TimedOut, Missed { what: "the child to exit".to_string(), within })));
        let status = output.as_ref().ok().map(|output| output.status);
        (output, status)
    });
    async { run.await? }
}

/// `wait_until` for async probes on tokio.
#[cfg(feature = "tokio")]
pub async fn wait_until_async<T>(what: &str, within: Duration, mut probe: impl AsyncFnMut() -> Option<T>) -> Result<T, Missed> {
    let start = Instant::now();
    let mut poll = FIRST_POLL;
    loop {
        if let Some(found) = probe().await {
            return Ok(found);
        }
        let left = within.saturating_sub(start.elapsed());
        if left.is_zero() {
            return Err(Missed { what: what.to_string(), within });
        }
        tokio::time::sleep(poll.min(left)).await;
        poll = next_poll(poll);
    }
}

/// `wait_until_async` for a probe that does not await: its closure borrows nothing across an await, so the future stays `Send` in
/// a spawned task.
#[cfg(feature = "tokio")]
pub async fn poll_until_async<T>(what: &str, within: Duration, mut probe: impl FnMut() -> Option<T>) -> Result<T, Missed> {
    let start = Instant::now();
    let mut poll = FIRST_POLL;
    loop {
        if let Some(found) = probe() {
            return Ok(found);
        }
        let left = within.saturating_sub(start.elapsed());
        if left.is_zero() {
            return Err(Missed { what: what.to_string(), within });
        }
        tokio::time::sleep(poll.min(left)).await;
        poll = next_poll(poll);
    }
}

/// `pace` on tokio.
#[cfg(feature = "tokio")]
pub async fn pace_async(what: &str, duration: Duration) {
    let _ = what;
    tokio::time::sleep(duration).await;
}

/// `retry` for async operations on tokio.
#[cfg(feature = "tokio")]
pub async fn retry_async<T, E>(what: &str, policy: Backoff, mut attempt: impl AsyncFnMut() -> Result<T, E>) -> Result<T, Exhausted<E>> {
    let mut pause = policy.first;
    let mut tried = 0;
    loop {
        tried += 1;
        match attempt().await {
            Ok(value) => return Ok(value),
            Err(last) if tried >= policy.attempts.max(1) => return Err(Exhausted { what: what.to_string(), attempts: tried, last }),
            Err(_) => {
                tokio::time::sleep(pause).await;
                pause = (pause * 2).min(policy.longest);
            }
        }
    }
}
