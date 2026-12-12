//! Where a batch of OTLP records goes, and the chain that sends one batch to several places: the local measurement receiver and
//! Better Stack at once, one of them failing never stopping the other.
use super::otlp;
use crate::Destination;
use serde_json::Value;

pub trait SpanSink: Send {
    /// Sends one OTLP/HTTP JSON body to `path` (`/v1/logs` or `/v1/traces`).
    fn send(&self, path: &str, body: &Value) -> Result<(), String>;
}

impl SpanSink for Destination {
    fn send(&self, path: &str, body: &Value) -> Result<(), String> {
        otlp::post(self, path, body)
    }
}

pub struct Chain(Vec<Box<dyn SpanSink>>);

impl SpanSink for Chain {
    /// Every sink gets the batch; the error names each one that failed.
    fn send(&self, path: &str, body: &Value) -> Result<(), String> {
        let failures: Vec<String> = self.0.iter().filter_map(|sink| sink.send(path, body).err()).collect();
        if failures.is_empty() { Ok(()) } else { Err(failures.join("; ")) }
    }
}

/// One sink for any number of them: none is `None`, one is itself, several are a [`Chain`].
pub fn chain(mut sinks: Vec<Box<dyn SpanSink>>) -> Option<Box<dyn SpanSink>> {
    match sinks.len() {
        0 => None,
        1 => sinks.pop(),
        _ => Some(Box::new(Chain(sinks))),
    }
}

/// The sinks the environment names: Better Stack (`Destination::from_env`) and the loopback receiver of `wf --performance`.
pub fn from_env() -> Option<Box<dyn SpanSink>> {
    let remote = Destination::from_env().map(|d| Box::new(d) as Box<dyn SpanSink>);
    let local = Destination::loopback_from_env().map(|d| Box::new(d) as Box<dyn SpanSink>);
    chain(remote.into_iter().chain(local).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    struct Recorder(Arc<Mutex<Vec<String>>>, Option<&'static str>);

    impl SpanSink for Recorder {
        fn send(&self, path: &str, _: &Value) -> Result<(), String> {
            self.0.lock().unwrap().push(path.to_string());
            self.1.map_or(Ok(()), |error| Err(error.to_string()))
        }
    }

    #[test]
    fn given_a_failing_sink_first_when_a_batch_is_sent_then_the_next_sink_still_gets_it_and_the_error_is_reported() {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let both = chain(vec![Box::new(Recorder(seen.clone(), Some("HTTP 503"))), Box::new(Recorder(seen.clone(), None))]).unwrap();
        assert_eq!(both.send("/v1/traces", &Value::Null), Err("HTTP 503".into()));
        assert_eq!(*seen.lock().unwrap(), ["/v1/traces", "/v1/traces"]);
    }

    #[test]
    fn given_no_sinks_or_one_when_chained_then_there_is_no_wrapper() {
        assert!(chain(Vec::new()).is_none());
        let seen = Arc::new(Mutex::new(Vec::new()));
        assert!(chain(vec![Box::new(Recorder(seen.clone(), None))]).unwrap().send("/v1/logs", &Value::Null).is_ok());
        assert_eq!(seen.lock().unwrap().len(), 1);
    }
}
