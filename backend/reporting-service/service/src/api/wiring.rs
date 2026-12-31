//! The composition root: `main` fills [`Ports`] with the real adapters, the flow tests with doubles, and both get the same
//! router and the same sampling jobs.
use super::scheduler::{Scheduler, Sweeps};
use super::{app, AppState};
use axum::Router;
use reporting_core::application::ports::{Clock, DockerEngine, Heartbeat, HostReaders, MetricsStore, PlanSource, RunnerSource, SamplePublisher};
use reporting_core::application::reports::{CountSamplesHandler, CurrentSamplesHandler, HeadroomHandler, ListPlansHandler, MetricSeriesHandler, ShowPlanHandler, ShowRunHandler};
use reporting_core::application::sampling::{SampleContainersHandler, SampleHostHandler, SampleRunnerHandler, SampleStorageHandler};
use reporting_core::application::storage::PruneSamplesHandler;
use reporting_core::domain::prune::StoragePolicy;
use reporting_core::domain::schedule::Intervals;
use std::sync::Arc;
use std::time::Instant;
use use_case::UseCase;

/// Everything the service reaches outside its own code.
pub struct Ports {
    pub store: Arc<dyn MetricsStore>,
    pub docker: Arc<dyn DockerEngine>,
    pub host: Arc<dyn HostReaders>,
    pub plans: Arc<dyn PlanSource>,
    pub clock: Arc<dyn Clock>,
    /// How full the metrics may fill the database before the oldest rows are cut.
    pub policy: StoragePolicy,
    /// Told after every host sweep; `NoHeartbeat` when none is configured.
    pub heartbeat: Arc<dyn Heartbeat>,
    /// Gets every sweep's samples after they are stored; `NoPublisher` when no metrics sink is configured.
    pub publisher: Arc<dyn SamplePublisher>,
    /// The CI runner as GitHub sees it; none when GitHub is not configured.
    pub runner: Option<Arc<dyn RunnerSource>>,
    /// The commit the image was built from; `/health` says `unknown` without one.
    pub commit: Option<String>,
}

pub struct App {
    router: Router,
    sweeps: Sweeps,
}

impl App {
    pub fn new(ports: Ports) -> Self {
        let Ports { store, docker, host, plans, clock, policy, heartbeat, publisher, runner, commit } = ports;
        let sweeps = Sweeps {
            containers: UseCase::bind(SampleContainersHandler::new(docker.clone(), clock.clone(), store.clone(), publisher.clone())),
            host: UseCase::bind(SampleHostHandler { readers: host, heartbeat, clock: clock.clone(), store: store.clone(), publisher: publisher.clone() }),
            storage: UseCase::bind(SampleStorageHandler { docker, clock: clock.clone(), store: store.clone(), publisher: publisher.clone() }),
            runner: runner.map(|runner| UseCase::bind(SampleRunnerHandler::new(runner, clock.clone(), store.clone(), publisher))),
            prune: UseCase::bind(PruneSamplesHandler { store: store.clone(), policy }),
        };
        let state = AppState {
            count: UseCase::bind(CountSamplesHandler { store: store.clone() }),
            current: UseCase::bind(CurrentSamplesHandler { store: store.clone() }),
            headroom: UseCase::bind(HeadroomHandler { store: store.clone() }),
            series: UseCase::bind(MetricSeriesHandler { store, clock }),
            plans: UseCase::bind(ListPlansHandler { plans: plans.clone() }),
            plan: UseCase::bind(ShowPlanHandler { plans: plans.clone() }),
            run: UseCase::bind(ShowRunHandler { plans }),
            started: Instant::now(),
            commit: commit.unwrap_or_else(|| "unknown".into()),
        };
        Self { router: app(state), sweeps }
    }

    /// The read API with its middleware.
    pub fn router(&self) -> Router {
        self.router.clone()
    }

    /// The periodic sweeps; they run until the returned scheduler is stopped.
    pub fn start_sampling(&self, intervals: Intervals) -> Scheduler {
        Scheduler::start(self.sweeps.clone(), intervals)
    }
}
