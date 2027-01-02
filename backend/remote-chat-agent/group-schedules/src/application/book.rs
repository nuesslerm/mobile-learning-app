//! The schedules as kept, their runs, and the numbered `schedules` stream. Every change to the schedules and every run is an event on the
//! stream, numbered by a count of its own that starts from the service's base, so a `seq` of an earlier run is older than any tail and gets a
//! reset; the last `keep` events are kept, so a caller that lost the stream resumes by `seq`.
use super::failure::Failure;
use super::ports::{Clock, Ids, RunRequest, ScheduleStore, Started, Stored, TurnTrigger};
use agent_api_proto::Event;
use agent_api_schedules::watch::{self, SubscribeResult};
use agent_api_schedules::{RunSource, RunState, RunStatus, RunView, TaskView, WebhookView, MAX_RUNS_KEPT};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard};
use tokio::sync::watch as signal;

/// How many events the stream keeps for a caller that resumes.
pub(crate) const KEEP: usize = 256;

pub(crate) type Pending = Box<dyn FnOnce(u64) -> Event + Send>;

struct Log {
    seq: u64,
    events: VecDeque<Event>,
    changed: signal::Sender<u64>,
    keep: usize,
}

impl Log {
    fn oldest(&self) -> u64 {
        self.events.front().map_or(self.seq + 1, |e| e.seq)
    }

    fn push(&mut self, make: Pending) {
        self.seq += 1;
        self.events.push_back(make(self.seq));
        if self.events.len() > self.keep {
            self.events.pop_front();
        }
        self.changed.send_replace(self.seq);
    }
}

/// Events after a `seq`, or that they are no longer all kept.
pub(crate) struct Since {
    pub events: Vec<Event>,
    pub lost: bool,
}

/// A subscription as opened: what to answer, where the stream continues from, and the wake-ups of the stream.
pub(crate) struct Opened {
    pub result: SubscribeResult,
    pub from: u64,
    pub changes: signal::Receiver<u64>,
}

pub struct ScheduleBook {
    pub(crate) clock: Arc<dyn Clock>,
    pub(crate) ids: Arc<dyn Ids>,
    store: Arc<dyn ScheduleStore>,
    trigger: Arc<dyn TurnTrigger>,
    log: Mutex<Log>,
}

impl ScheduleBook {
    /// `base` is the `seq` the stream counts on from: above any an earlier run of the service gave out.
    pub fn new(store: Arc<dyn ScheduleStore>, clock: Arc<dyn Clock>, ids: Arc<dyn Ids>, trigger: Arc<dyn TurnTrigger>, base: u64, keep: usize) -> ScheduleBook {
        let log = Log { seq: base, events: VecDeque::new(), changed: signal::channel(base).0, keep: keep.max(1) };
        ScheduleBook { clock, ids, store, trigger, log: Mutex::new(log) }
    }

    fn log(&self) -> MutexGuard<'_, Log> {
        self.log.lock().unwrap_or_else(|p| p.into_inner())
    }

    pub(crate) fn all(&self) -> Result<Vec<Stored>, Failure> {
        self.store.load().map_err(Failure::unavailable)
    }

    pub(crate) fn tasks(&self) -> Result<Vec<TaskView>, Failure> {
        Ok(self.all()?.into_iter().map(|s| s.task).collect())
    }

    /// Reads, changes and writes the schedules under the one lock, and numbers the events `change` asks for only when the write succeeded.
    pub(crate) fn edit<R>(&self, change: impl FnOnce(&mut Vec<Stored>, &mut Vec<Pending>) -> Result<R, Failure>) -> Result<R, Failure> {
        let mut log = self.log();
        let mut all = self.store.load().map_err(Failure::unavailable)?;
        let mut pending = Vec::new();
        let result = change(&mut all, &mut pending)?;
        self.store.save(&all).map_err(Failure::unavailable)?;
        for make in pending {
            log.push(make);
        }
        Ok(result)
    }

    pub(crate) fn announce(&self, make: Pending) {
        self.log().push(make);
    }

    pub(crate) fn stored(&self, id: &str) -> Result<Stored, Failure> {
        self.all()?.into_iter().find(|s| s.task.id == id).ok_or_else(|| Failure::not_found(id))
    }

    /// One run: the turn is started through the agent group, and the run recorded as it began or failed to; a turn that began is waited for, in the
    /// background, to record how it ended. A refusal to start is the error, and is a recorded run too.
    pub(crate) async fn fire(self: &Arc<Self>, task: &TaskView, source: RunSource, prompt: Option<String>) -> Result<RunView, Failure> {
        let (run_id, now) = (self.ids.id("run"), self.clock.now_ms());
        let mut run = RunView { run: run_id.clone(), schedule: task.id.clone(), source, at_ms: now, state: RunState::Started, thread: None, turn: None, error: None };
        if source == RunSource::Timer && task.last_run_status == RunStatus::Running {
            run.state = RunState::Skipped;
            run.error = Some("the previous turn of this schedule still runs".into());
            self.record(&run, None)?;
            return Ok(run);
        }
        let request = RunRequest { schedule: task.id.clone(), run: run_id, title: task.title.clone(), prompt: prompt.unwrap_or_else(|| task.prompt.clone()), workspace: task.workspace.clone(), driver: task.driver.clone(), model: task.model.clone(), thread: task.thread.clone(), runtime_mode: task.runtime_mode.clone(), interaction_mode: task.interaction_mode.clone() };
        match self.trigger.start(&request).await {
            Ok(started) => {
                (run.thread, run.turn) = (Some(started.thread.clone()), Some(started.turn.clone()));
                self.record(&run, Some(RunStatus::Running))?;
                let (this, spawned) = (self.clone(), run.clone());
                tokio::spawn(async move { this.settle(spawned, started).await });
                Ok(run)
            }
            Err(refusal) => {
                run.state = RunState::Failed;
                run.error = Some(refusal.message.clone());
                self.record(&run, Some(RunStatus::Failed))?;
                Err(refusal.into())
            }
        }
    }

    async fn settle(self: Arc<Self>, mut run: RunView, started: Started) {
        let end = self.trigger.finished(&started).await;
        (run.at_ms, run.state, run.error) = (self.clock.now_ms(), if end.is_ok() { RunState::Succeeded } else { RunState::Failed }, end.err());
        let status = if run.state == RunState::Succeeded { RunStatus::Succeeded } else { RunStatus::Failed };
        // The schedule may be gone by now: its run is still announced
        let _ = self.record_if_running(&run, status);
    }

    fn record_if_running(&self, run: &RunView, status: RunStatus) -> Result<(), Failure> {
        self.edit(|all, pending| {
            if let Some(s) = all.iter_mut().find(|s| s.task.id == run.schedule) {
                // the kept run keeps when it began; only how it ended changes
                if let Some(kept) = s.runs.iter_mut().find(|r| r.run == run.run) {
                    (kept.state, kept.error) = (run.state, run.error.clone());
                }
                if s.task.last_run_status == RunStatus::Running {
                    s.task.last_run_status = status;
                    s.task.last_run_error = run.error.clone();
                }
            }
            let run = run.clone();
            pending.push(Box::new(move |seq| watch::run_event(seq, &run)));
            Ok(())
        })
    }

    /// Notes the run on its schedule (`status` none leaves the status alone) and announces it.
    fn record(&self, run: &RunView, status: Option<RunStatus>) -> Result<(), Failure> {
        self.edit(|all, pending| {
            if let Some(s) = all.iter_mut().find(|s| s.task.id == run.schedule) {
                keep(&mut s.runs, run.clone());
                if let Some(status) = status {
                    s.task.last_run_ms = Some(run.at_ms);
                    s.task.last_run_status = status;
                    s.task.last_run_error = run.error.clone();
                    s.task.run_count += 1;
                }
            }
            let run = run.clone();
            pending.push(Box::new(move |seq| watch::run_event(seq, &run)));
            Ok(())
        })
    }

    /// A caller with no `after_seq`, one older than the tail and one ahead of the stream or from an earlier run each get `reset` true for the first,
    /// the last two; a caller within the tail has its missed events follow. `tasks` is always the schedules as they are.
    pub(crate) fn open(&self, after_seq: Option<u64>) -> Result<Opened, Failure> {
        let log = self.log();
        let tasks = self.tasks()?;
        let reset = after_seq.is_some_and(|after| after > log.seq || after + 1 < log.oldest());
        let resumed = after_seq.filter(|_| !reset);
        let result = SubscribeResult { topic: watch::TOPIC.into(), tasks, seq: log.seq, reset };
        Ok(Opened { result, from: resumed.unwrap_or(log.seq), changes: log.changed.subscribe() })
    }

    pub(crate) fn since(&self, after: u64) -> Since {
        let log = self.log();
        Since { events: log.events.iter().filter(|e| e.seq > after).cloned().collect(), lost: after + 1 < log.oldest() }
    }
}

/// A run added to a schedule's kept runs; the oldest finished one goes while more than `MAX_RUNS_KEPT` finished ones are kept.
fn keep(runs: &mut Vec<RunView>, run: RunView) {
    runs.push(run);
    while runs.iter().filter(|r| r.state != RunState::Started).count() > MAX_RUNS_KEPT {
        let Some(oldest) = runs.iter().position(|r| r.state != RunState::Started) else { break };
        runs.remove(oldest);
    }
}

pub(crate) fn webhook_view(stored: &Stored) -> Option<WebhookView> {
    stored.task.schedule.is_webhook().then(|| WebhookView { path: agent_api_schedules::webhook_path(&stored.task.id), has_token: stored.token_digest.is_some() })
}
