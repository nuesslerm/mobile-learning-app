//! Waiting for an event, never for a guessed duration. Every wait names what it waits for and the deadline by which it
//! must have happened; when it does not, the error says what never happened. These functions are the only place in the
//! repository allowed to sleep (`wf check --waits`): a call site waits on an event, the polling an event without a
//! notification needs stays in here. `pace` is the one deliberate duration: time that is the behaviour (input timing, a
//! frame rate, a simulated latency), named so a reader sees why it passes.
//! A child process and a connection are also a `tracing` span each, so a program that starts them here is traced without a word of its own.

mod infrastructure;

pub use infrastructure::waits::{connect, output, output_with_input, pace, parse_duration, retry, spawn, status, wait_until, Backoff, Exhausted, Missed, CONNECT_DEADLINE, TOOL_DEADLINE};
#[cfg(feature = "tokio")]
pub use infrastructure::waits::{pace_async, poll_until_async, retry_async, wait_until_async};
#[cfg(feature = "tokio-process")]
pub use infrastructure::waits::{output_async, run_async, spawn_async};
