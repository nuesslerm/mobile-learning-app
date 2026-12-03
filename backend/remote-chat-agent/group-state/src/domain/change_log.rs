//! The change log of the state groups: a stream per scope, numbered by a count of its own that starts from a base (the service's start time in
//! microseconds), so a `seq` of an earlier run is older than any tail and gets a reset. The last `keep` events are kept, so a caller that lost the
//! stream resumes by `seq`, and one older than that gets a reset. It holds no values; the store port keeps those.
use agent_api_proto::Event;
use agent_api_state::watch::changed_event;
use serde_json::Value;
use std::collections::{HashMap, VecDeque};
use tokio::sync::watch;

/// Events kept per scope.
pub const KEEP: usize = 256;

struct Stream {
    seq: u64,
    events: VecDeque<Event>,
    changed: watch::Sender<u64>,
}

impl Stream {
    fn new(base: u64) -> Stream {
        Stream { seq: base, events: VecDeque::new(), changed: watch::channel(base).0 }
    }

    fn oldest(&self) -> u64 {
        self.events.front().map_or(self.seq + 1, |e| e.seq)
    }
}

/// Events after a `seq`, or that they are no longer all kept.
pub struct Since {
    pub events: Vec<Event>,
    pub lost: bool,
}

/// Where a caller stands in a scope's stream: its current `seq`, whether the caller must start over, where its events continue from, and the wake-ups.
pub struct Position {
    pub seq: u64,
    pub reset: bool,
    pub resumed: bool,
    pub from: u64,
    pub changes: watch::Receiver<u64>,
}

pub struct ChangeLog {
    keep: usize,
    base: u64,
    streams: HashMap<String, Stream>,
}

impl ChangeLog {
    pub fn new(keep: usize, base: u64) -> ChangeLog {
        ChangeLog { keep: keep.max(1), base, streams: HashMap::new() }
    }

    /// Numbers a change on the scope's stream, keeps it among the last `keep` and wakes the scope's watchers.
    pub fn record(&mut self, scope: &str, key: &str, value: &Value) {
        let stream = self.streams.entry(scope.to_string()).or_insert_with(|| Stream::new(self.base));
        stream.seq += 1;
        stream.events.push_back(changed_event(stream.seq, scope, key, value));
        if stream.events.len() > self.keep {
            stream.events.pop_front();
        }
        stream.changed.send_replace(stream.seq);
    }

    /// A caller with no `after_seq`, one older than the tail and one ahead of the stream or from an earlier run (the service restarted) must start over;
    /// a caller within the tail resumes, its missed events follow.
    pub fn open(&mut self, scope: &str, after_seq: Option<u64>) -> Position {
        let stream = self.streams.entry(scope.to_string()).or_insert_with(|| Stream::new(self.base));
        let reset = after_seq.is_some_and(|after| after > stream.seq || after + 1 < stream.oldest());
        let resumed = after_seq.filter(|_| !reset);
        Position { seq: stream.seq, reset, resumed: resumed.is_some(), from: resumed.unwrap_or(stream.seq), changes: stream.changed.subscribe() }
    }

    pub fn since(&self, scope: &str, after: u64) -> Since {
        match self.streams.get(scope) {
            Some(stream) => Since { events: stream.events.iter().filter(|e| e.seq > after).cloned().collect(), lost: after + 1 < stream.oldest() },
            None => Since { events: Vec::new(), lost: false },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn given_two_writes_when_the_log_is_read_then_they_are_numbered_from_the_base_in_order() {
        let mut log = ChangeLog::new(8, 100);
        log.record("phone", "a", &json!(1));
        log.record("phone", "b", &json!(2));
        let since = log.since("phone", 100);
        assert_eq!(since.events.iter().map(|e| e.seq).collect::<Vec<_>>(), [101, 102]);
        assert!(!since.lost);
    }

    #[test]
    fn given_more_writes_than_the_tail_keeps_when_an_old_seq_asks_then_the_log_says_events_were_lost() {
        let mut log = ChangeLog::new(2, 0);
        for n in 0..5 {
            log.record("phone", "k", &json!(n));
        }
        assert!(log.since("phone", 1).lost);
        assert!(!log.since("phone", 3).lost);
    }

    #[test]
    fn given_a_seq_from_an_earlier_run_when_a_caller_opens_then_it_must_start_over() {
        let mut log = ChangeLog::new(8, 1_000);
        log.record("phone", "k", &json!(1));
        assert!(log.open("phone", Some(5_000)).reset, "ahead of the stream: the service restarted");
        assert!(!log.open("phone", Some(1_000)).reset, "within the tail: it resumes");
        assert!(!log.open("phone", None).reset && !log.open("phone", None).resumed, "no seq: fresh values, no reset");
    }

    #[test]
    fn given_two_scopes_when_one_is_written_then_the_other_stream_is_untouched() {
        let mut log = ChangeLog::new(8, 0);
        log.record("phone", "k", &json!(1));
        assert!(log.since("tablet", 0).events.is_empty());
    }
}
