//! The metadata stream of one workspace's terminals: upserts and removals numbered from 1 by a count of its own, the last `KEEP` kept so a
//! caller that lost the stream resumes by `seq`; one older than that is answered with the terminals as they are (a reset).
use agent_api_proto::Event;
use agent_api_terminal::{remove_event, upsert_event, TerminalInfo};
use std::sync::Mutex;
use tokio::sync::watch;

const KEEP: usize = 256;

#[derive(Default)]
struct Log {
    seq: u64,
    events: Vec<Event>,
}

pub(crate) struct MetaLog {
    workspace: String,
    log: Mutex<Log>,
    changed: watch::Sender<u64>,
}

/// Events after a `seq`, or that they are no longer all kept.
pub(crate) struct Since {
    pub events: Vec<Event>,
    pub lost: bool,
}

impl MetaLog {
    pub fn new(workspace: &str) -> MetaLog {
        MetaLog { workspace: workspace.to_string(), log: Mutex::default(), changed: watch::channel(0).0 }
    }

    fn log(&self) -> std::sync::MutexGuard<'_, Log> {
        self.log.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn push(&self, make: impl FnOnce(u64) -> Event) {
        let seq = {
            let mut log = self.log();
            log.seq += 1;
            let event = make(log.seq);
            log.events.push(event);
            if log.events.len() > KEEP {
                log.events.remove(0);
            }
            log.seq
        };
        self.changed.send_replace(seq);
    }

    pub fn upsert(&self, info: &TerminalInfo) {
        self.push(|seq| upsert_event(seq, info));
    }

    pub fn remove(&self, terminal: &str) {
        self.push(|seq| remove_event(seq, &self.workspace, terminal));
    }

    pub fn seq(&self) -> u64 {
        self.log().seq
    }

    pub fn watch(&self) -> watch::Receiver<u64> {
        self.changed.subscribe()
    }

    pub fn since(&self, after: u64) -> Since {
        let log = self.log();
        let oldest = log.events.first().map_or(log.seq + 1, |e| e.seq);
        Since { events: log.events.iter().filter(|e| e.seq > after).cloned().collect(), lost: after + 1 < oldest }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_three_removals_when_the_stream_is_read_then_they_are_numbered_from_one_and_since_returns_only_the_later_ones() {
        let log = MetaLog::new("w");
        for terminal in ["a", "b", "c"] {
            log.remove(terminal);
        }
        assert_eq!(log.seq(), 3);
        let since = log.since(1);
        assert_eq!(since.events.iter().map(|e| e.seq).collect::<Vec<_>>(), [2, 3]);
        assert!(!since.lost);
    }

    #[test]
    fn given_more_events_than_the_tail_keeps_when_an_old_seq_asks_then_the_stream_says_it_lost_events() {
        let log = MetaLog::new("w");
        for n in 0..(KEEP + 10) {
            log.remove(&format!("t{n}"));
        }
        assert!(log.since(2).lost);
        assert!(!log.since(log.seq() - 5).lost);
        assert_eq!(log.since(0).events.len(), KEEP);
    }

    #[test]
    fn given_a_watcher_when_a_change_is_recorded_then_it_is_woken_with_the_new_seq() {
        let log = MetaLog::new("w");
        let watcher = log.watch();
        log.remove("a");
        assert_eq!(*watcher.borrow(), 1);
    }
}
