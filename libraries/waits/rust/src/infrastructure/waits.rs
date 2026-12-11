use std::fmt;
use std::time::{Duration, Instant};

const FIRST_POLL: Duration = Duration::from_millis(1);
const LONGEST_POLL: Duration = Duration::from_millis(50);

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
