//! What every use case works with: the ports, the event engine, the runs it drives and what the server holds in memory.
use crate::application::engine::Engine;
use crate::application::held::Held;
use crate::application::ports::{AgentApi, AuthStore, Clock, HostProbe, Ids, Log, MetaStore, ModelCatalog, StorageProbe, Waiter};
use crate::application::runner::Runner;
use serde_json::{Value, json};
use std::convert::Infallible;
use std::sync::{Arc, Mutex};
use t3_contracts::wire;
use t3_contracts::wire::Environment;
use use_case::blocking::{Handler, Message, UseCase};

#[derive(Debug, Clone)]
pub struct EnvironmentInfo {
    pub id: String,
    pub label: String,
    pub os: String,
    pub arch: String,
    pub server_version: String,
    pub cwd: String,
}

/// An HTTP answer the core decided on instead of a result.
#[derive(Debug)]
pub struct Refusal {
    pub status: u16,
    pub body: Value,
}

#[derive(Debug, Clone)]
pub struct Principal {
    pub token_id: String,
    pub scopes: Vec<String>,
    pub expires_at: i64,
}

pub struct Parts {
    pub env: EnvironmentInfo,
    pub auth: Arc<dyn AuthStore>,
    pub clock: Arc<dyn Clock>,
    /// How the core waits for what it is not told about.
    pub waiter: Arc<dyn Waiter>,
    pub ids: Arc<dyn Ids>,
    pub log: Arc<dyn Log>,
    pub catalog: Arc<dyn ModelCatalog>,
    pub engine: Arc<Engine>,
    pub agent: Arc<dyn AgentApi>,
    /// What links a thread's rows to its log in the agent API: the turn of each run and how far the log is folded.
    pub meta: Arc<dyn MetaStore>,
    /// The machine `server.getHostResources` reads.
    pub host: Arc<dyn HostProbe>,
    /// The database `server.getDatabaseStorage` measures.
    pub storage: Arc<dyn StorageProbe>,
    /// `T3_GUEST_HOST`: the address a guest reaches a link at; none, and no link can be made.
    pub guest_host: Option<String>,
}

#[derive(Clone)]
pub struct Core(pub(crate) Arc<Parts>, pub(super) Arc<Runner>, pub(crate) Arc<Held>, pub(super) Arc<Mutex<()>>);

pub(crate) fn refuse(status: u16, body: Value) -> Refusal {
    Refusal { status, body }
}

impl Refusal {
    /// An answer with no body, which the pin gives a request its schema refuses.
    pub(crate) fn bare(status: u16) -> Refusal {
        Refusal { status, body: Value::Null }
    }
}

impl Core {
    /// Runs one use case in its span.
    pub(crate) fn run<M: Message>(&self, message: M) -> Result<M::Output, M::Error>
    where
        Core: Handler<M>,
    {
        UseCase::bind(self.clone()).run(message)
    }

    /// Runs one that cannot fail.
    pub(crate) fn answer<M: Message<Error = Infallible>>(&self, message: M) -> M::Output
    where
        Core: Handler<M>,
    {
        let Ok(answer) = self.run(message);
        answer
    }

    pub fn new(parts: Parts) -> Core {
        let runner = Arc::new(Runner::new(parts.agent.clone(), parts.engine.clone(), parts.meta.clone(), parts.log.clone(), parts.waiter.clone()));
        Core(Arc::new(parts), runner, Arc::new(Held::default()), Arc::default())
    }

    pub(crate) fn turn_of_started_run(&self, run: &str) -> Option<String> {
        self.1.turn_of_started_run(run)
    }

    pub(crate) fn agent(&self) -> &dyn AgentApi {
        self.1.agent()
    }

    /// Catches a thread's rows up with its log in the agent API before they are read.
    pub(crate) fn sync_thread(&self, thread: &str) {
        self.1.sync_thread(thread);
    }

    pub(crate) fn env(&self) -> &EnvironmentInfo {
        &self.0.env
    }

    pub(crate) fn engine(&self) -> &Engine {
        &self.0.engine
    }

    pub(crate) fn now_ms(&self) -> i64 {
        self.0.clock.now_ms()
    }

    pub(crate) fn waiter(&self) -> &dyn Waiter {
        &*self.0.waiter
    }

    pub(crate) fn log(&self, name: &'static str, fields: &[(&'static str, String)]) {
        self.0.log.event(name, fields);
    }

    fn environment(&self) -> Environment<'_> {
        let e = &self.0.env;
        Environment { id: &e.id, label: &e.label, os: &e.os, arch: &e.arch, server_version: &e.server_version }
    }

    pub(crate) fn descriptor(&self) -> Value {
        wire::descriptor(&self.environment())
    }

    pub(crate) fn store_failed(&self, event: &'static str, error: String) -> Refusal {
        self.log(event, &[("error", error)]);
        refuse(500, json!({"code": "internal", "message": "The server could not reach its store."}))
    }
}
