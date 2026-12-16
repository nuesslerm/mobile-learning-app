//! Waiting for an event, never for a guessed duration. Every wait names what it waits for and the deadline by which it
//! must have happened; when it does not, the error says what never happened. These functions are the only place in the
//! repository allowed to sleep (`wf check --waits`): a call site waits on an event, the polling an event without a
//! notification needs stays in here. `pace` is the one deliberate duration: time that is the behaviour (input timing, a
//! frame rate, a simulated latency), named so a reader sees why it passes.

mod infrastructure;

pub use infrastructure::waits::{output, output_with_input, pace, parse_duration, status, retry, wait_until, Backoff, Exhausted, Missed};
#[cfg(feature = "tokio")]
pub use infrastructure::waits::{pace_async, poll_until_async, retry_async, wait_until_async};
