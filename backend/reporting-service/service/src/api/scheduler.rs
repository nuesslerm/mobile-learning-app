//! Five periodic jobs (the runner one only with a runner to watch). A job whose previous run is still going skips its tick (and says so) instead of piling up.
use reporting_core::application::ports::PortError;
use reporting_core::application::sampling::{SampleContainers, SampleHost, SampleRunner, SampleStorage};
use reporting_core::application::storage::PruneSamples;
use reporting_core::domain::schedule::Intervals;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Notify;
use tokio::task::JoinHandle;
use tokio::time::{interval_at, Instant, MissedTickBehavior};
use use_case::{Message, UseCase};

/// How late a tick may fire before it is reported.
const LATE_TICK: Duration = Duration::from_secs(5);

/// What runs on a timer; the runner's only with a runner to watch.
#[derive(Clone)]
pub struct Sweeps {
    pub containers: UseCase<SampleContainers>,
    pub host: UseCase<SampleHost>,
    pub storage: UseCase<SampleStorage>,
    pub runner: Option<UseCase<SampleRunner>>,
    pub prune: UseCase<PruneSamples>,
}

pub struct Scheduler {
    handles: Vec<JoinHandle<()>>,
    running: Arc<Running>,
}

/// The runs in flight across all jobs, and a wake-up for when the last one ends.
#[derive(Default)]
struct Running {
    count: AtomicUsize,
    idle: Notify,
}

fn job<M: Message<Error = PortError> + Default>(label: &'static str, every: Duration, running: Arc<Running>, use_case: UseCase<M>) -> JoinHandle<()> {
    let in_flight = Arc::new(AtomicBool::new(false));
    tokio::spawn(async move {
        // The first run is one interval after start, like a timer, not at start.
        let mut ticks = interval_at(Instant::now() + every, every);
        ticks.set_missed_tick_behavior(MissedTickBehavior::Skip);
        loop {
            let due = ticks.tick().await;
            // A tick that fires long after it was due means the whole host (or this process) was stalled.
            let late = Instant::now().saturating_duration_since(due);
            if late >= LATE_TICK {
                tracing::warn!(job = label, late_ms = late.as_millis() as u64, "scheduler.tick_late");
            }
            if in_flight.swap(true, Ordering::AcqRel) {
                tracing::warn!(job = label, "scheduler.tick_skipped");
                continue;
            }
            let (use_case, in_flight, running) = (use_case.clone(), in_flight.clone(), running.clone());
            running.count.fetch_add(1, Ordering::AcqRel);
            tokio::spawn(async move {
                if let Err(error) = use_case.run(M::default()).await {
                    tracing::error!(job = label, error = %error, "scheduler.job_failed");
                }
                in_flight.store(false, Ordering::Release);
                if running.count.fetch_sub(1, Ordering::AcqRel) == 1 {
                    running.idle.notify_waiters();
                }
            });
        }
    })
}

impl Scheduler {
    pub fn start(sweeps: Sweeps, intervals: Intervals) -> Self {
        let running = Arc::new(Running::default());
        let mut handles = vec![
            job("containers", intervals.containers, running.clone(), sweeps.containers),
            job("host", intervals.host, running.clone(), sweeps.host),
            job("storage", intervals.storage, running.clone(), sweeps.storage),
            job("prune", intervals.prune, running.clone(), sweeps.prune),
        ];
        handles.extend(sweeps.runner.map(|runner| job("runner", intervals.runner, running.clone(), runner)));
        Self { handles, running }
    }

    pub fn stop(self) {
        for handle in self.handles {
            handle.abort();
        }
    }

    /// Stops the jobs and returns once none can run again and every run already started has ended.
    pub async fn stopped(self) {
        for handle in &self.handles {
            handle.abort();
        }
        for handle in self.handles {
            let _ = handle.await;
        }
        loop {
            let idle = self.running.idle.notified();
            tokio::pin!(idle);
            idle.as_mut().enable();
            if self.running.count.load(Ordering::Acquire) == 0 {
                return;
            }
            idle.await;
        }
    }
}
