use agent_api_client::{code, Client, Config, Error};
use agent_api_runs::{AskParams, RUNS_ASK};
use serde_json::Value;
use std::fmt;
use std::time::Duration;

const CONNECT: Duration = Duration::from_secs(10);

#[derive(Debug, Clone, PartialEq)]
pub struct Options {
    /// Bounds each attempt: opening the socket and the answer.
    pub deadline: Duration,
    pub attempts: u32,
    pub first: Duration,
    pub longest: Duration,
}

impl Default for Options {
    fn default() -> Options {
        Options { deadline: Duration::from_secs(90), attempts: 3, first: Duration::from_millis(500), longest: Duration::from_secs(5) }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Failure {
    pub code: String,
    pub message: String,
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for Failure {}

/// One attempt at `runs.ask`: the run the service reports, or the code and message it failed with.
pub trait Transport {
    fn attempt(&mut self, params: &AskParams, deadline: Duration) -> Result<Value, Failure>;
}

struct Socket<'a> {
    url: &'a str,
    bearer: &'a str,
}

impl Transport for Socket<'_> {
    fn attempt(&mut self, params: &AskParams, deadline: Duration) -> Result<Value, Failure> {
        let wrap = |e: Error| Failure { code: e.code, message: e.message };
        let mut config = Config::new(self.url, self.bearer);
        config.call_timeout = deadline;
        config.connect_timeout = CONNECT.min(deadline);
        let mut client = Client::connect(config).map_err(wrap)?;
        let params = serde_json::to_value(params).map_err(|e| Failure { code: code::PROTOCOL.to_string(), message: e.to_string() })?;
        client.call(RUNS_ASK, params).map(|answered| answered["run"].clone()).map_err(wrap)
    }
}

/// `runs.ask` over a socket to the service at `url` with a device `bearer`.
pub fn ask(url: &str, bearer: &str, params: &AskParams, options: &Options) -> Result<Value, Failure> {
    ask_over(&mut Socket { url, bearer }, params, options)
}

/// The same over any transport: only a socket that never opened or dropped is tried again.
pub fn ask_over(transport: &mut impl Transport, params: &AskParams, options: &Options) -> Result<Value, Failure> {
    let policy = waits::Backoff { first: options.first, longest: options.longest, attempts: options.attempts };
    let outcome = waits::retry("runs.ask", policy, || match transport.attempt(params, options.deadline) {
        Ok(run) => Ok(Ok(run)),
        Err(f) if f.code == code::CONNECT || f.code == code::DISCONNECTED => Err(f),
        Err(f) => Ok(Err(f)),
    });
    match outcome {
        Ok(settled) => settled,
        Err(spent) => Err(Failure { code: spent.last.code.clone(), message: spent.to_string() }),
    }
}
