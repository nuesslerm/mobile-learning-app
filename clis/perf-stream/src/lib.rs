//! `domain` is pure (the sample model and its summary); `infrastructure` holds the store and the HTTP server.
pub mod domain;
pub mod infrastructure;

use std::path::PathBuf;
use std::sync::Arc;

/// What `wf perf stream` was asked to measure from outside the app.
#[derive(Default)]
pub struct Options {
    pub log: Option<PathBuf>,
    pub site: Option<PathBuf>,
    /// A process name whose host-side CPU and memory fill the app's missing readings (for a simulator, `Expo Go.app`).
    pub host_process: Option<String>,
    /// Metro's `host:port`, whose inspector proxy leads to the Hermes profiler that fills the function times.
    pub functions_from: Option<String>,
}

/// `wf perf stream`: serve the feed (and the built dashboard when `site` is given) until the process is stopped.
pub fn run(addr: &str, options: Options) -> Result<(), String> {
    let store = Arc::new(infrastructure::store::LogStore::new(options.log.as_deref())?);
    let probes = infrastructure::server::Probes {
        host: options.host_process.map(|needle| Arc::new(infrastructure::ps_probe::PsProbe::new(&needle)) as Arc<dyn domain::ports::HostProbe>),
        functions: options.functions_from.map(|metro| Arc::new(infrastructure::hermes_probe::HermesProbe::start(&metro)) as Arc<dyn domain::ports::FunctionProbe>),
    };
    infrastructure::server::serve(addr, store, options.site, probes)
}
