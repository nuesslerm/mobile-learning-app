//! The journal of what happened that someone who was not looking would want to hear about. The service makes an entry when a turn finishes or
//! fails or asks for an answer; each is numbered from 1 within an epoch (a fresh one for each run of the service) and the last `KEEP` are kept.
//! Nothing here is written to disk: an epoch that ends takes its numbers with it, and a caller that still holds the old epoch is answered with
//! everything kept.

pub mod follow_notifications;
pub mod post_notification;
pub mod read_notifications;

use agent_api_service::notifications::{self as api, NotificationView};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard};
use super::ports::ActivityClock;
use tokio::sync::watch;

/// The longest a notification's body is, in characters.
pub(crate) const BODY_MAX: usize = 200;

struct Log {
    seq: u64,
    kept: VecDeque<NotificationView>,
    changed: watch::Sender<u64>,
}

pub struct Journal {
    clock: Arc<dyn ActivityClock>,
    epoch: String,
    keep: usize,
    log: Mutex<Log>,
}

impl Journal {
    /// `epoch` names this run of the service: it must differ between runs.
    pub fn new(clock: Arc<dyn ActivityClock>, epoch: String) -> Self {
        Self::keeping(clock, epoch, api::KEEP)
    }

    fn keeping(clock: Arc<dyn ActivityClock>, epoch: String, keep: usize) -> Self {
        Self { clock, epoch, keep: keep.max(1), log: Mutex::new(Log { seq: 0, kept: VecDeque::new(), changed: watch::channel(0).0 }) }
    }

    fn log(&self) -> MutexGuard<'_, Log> {
        self.log.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Makes an entry and tells the streams that follow the journal.
    fn post(&self, cause: &str, title: &str, body: &str, thread: Option<&str>, workspace: Option<&str>) {
        let at_ms = self.clock.now_ms();
        let mut log = self.log();
        log.seq += 1;
        let seq = log.seq;
        let id = format!("n-{}-{seq}", self.epoch.chars().take(8).collect::<String>());
        let entry = NotificationView { seq, id, cause: cause.into(), title: title.into(), body: body.chars().take(BODY_MAX).collect(), thread_id: thread.map(str::to_string), workspace: workspace.map(str::to_string), at_ms };
        log.kept.push_back(entry);
        if log.kept.len() > self.keep {
            log.kept.pop_front();
        }
        log.changed.send_replace(seq);
    }

    /// The entries kept after `after_seq`; all of them when `epoch` is another run's, because its `seq` counts something else.
    pub(crate) fn since(&self, after_seq: u64, epoch: Option<&str>) -> Vec<NotificationView> {
        let log = self.log();
        let everything = epoch.is_some_and(|e| e != self.epoch);
        log.kept.iter().filter(|n| everything || n.seq > after_seq).cloned().collect()
    }

    /// Where a stream opened with `after_seq` starts, and whether that could not be honoured.
    fn open(&self, after_seq: Option<u64>, epoch: Option<&str>) -> (u64, u64, bool) {
        let log = self.log();
        let oldest = log.kept.front().map_or(log.seq + 1, |n| n.seq);
        match after_seq {
            Some(after) if epoch.is_none_or(|e| e == self.epoch) && after <= log.seq && after + 1 >= oldest => (log.seq, after, false),
            Some(_) => (log.seq, log.seq, true),
            None => (log.seq, log.seq, false),
        }
    }

    fn after(&self, seq: u64) -> (Vec<NotificationView>, bool) {
        let log = self.log();
        let oldest = log.kept.front().map_or(log.seq + 1, |n| n.seq);
        (log.kept.iter().filter(|n| n.seq > seq).cloned().collect(), seq + 1 < oldest)
    }
}

#[cfg(test)]
mod tests {
    use super::{ActivityClock, Journal};
    use agent_api_service::notifications::{cause, NotificationView};
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::Arc;

    struct Tick(AtomicU64);

    impl ActivityClock for Tick {
        fn now_ms(&self) -> u64 {
            self.0.fetch_add(1, Ordering::SeqCst)
        }
    }

    fn journal(epoch: &str, keep: usize) -> Journal {
        Journal::keeping(Arc::new(Tick(AtomicU64::new(100))), epoch.into(), keep)
    }

    #[test]
    fn given_three_entries_when_read_since_a_seq_then_only_the_later_ones_come_and_another_epoch_gets_everything_kept() {
        // Given a journal that kept the last two of three entries
        let j = journal("epoch-aaaa-1", 2);
        for n in 1..=3 {
            j.post(cause::TURN_COMPLETED, "T", &format!("body {n}"), Some("t1"), Some("w1"));
        }
        // When read since 2, since 3, since 0 and since 3 from another epoch
        let seqs = |entries: Vec<NotificationView>| entries.iter().map(|n| n.seq).collect::<Vec<_>>();
        // Then the later ones come, none past the end, what is kept for 0, and everything kept for another epoch (the seq counts something else)
        assert_eq!(seqs(j.since(2, Some("epoch-aaaa-1"))), [3]);
        assert_eq!(seqs(j.since(3, None)), Vec::<u64>::new());
        assert_eq!(seqs(j.since(0, None)), [2, 3]);
        assert_eq!(seqs(j.since(3, Some("epoch-bbbb-2"))), [2, 3]);
        let last = j.since(0, None).pop().unwrap();
        assert_eq!((last.id.as_str(), last.at_ms, last.thread_id.as_deref(), last.workspace.as_deref()), ("n-epoch-aa-3", 102, Some("t1"), Some("w1")));
    }

    #[test]
    fn given_a_stream_asked_to_resume_when_it_opens_then_it_starts_where_asked_when_it_can_and_from_now_with_reset_when_it_cannot() {
        // Given a journal of three entries with the first gone
        let j = journal("e", 2);
        for _ in 0..3 {
            j.post(cause::TURN_FAILED, "T", "b", None, None);
        }
        // Then no seq starts from now, a seq inside what is kept starts there, and an older one, a later one or another epoch resets
        assert_eq!(j.open(None, None), (3, 3, false));
        assert_eq!(j.open(Some(1), Some("e")), (3, 1, false));
        assert_eq!(j.open(Some(0), None), (3, 3, true));
        assert_eq!(j.open(Some(9), None), (3, 3, true));
        assert_eq!(j.open(Some(2), Some("other")), (3, 3, true));
    }
}
