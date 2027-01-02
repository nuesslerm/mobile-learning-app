use crate::domain::ports::{FunctionProbe, FunctionWindow};
use crate::domain::self_time::{top_functions, CpuProfile};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const TOP_FUNCTIONS: usize = 15;
const WINDOW: Duration = Duration::from_secs(1);
const RETRY: Duration = Duration::from_secs(3);

/// Samples the app's JS thread over Hermes' debugger protocol, the way Chrome DevTools does: start the profiler, wait a window, stop it and
/// total the self time per function. Metro's inspector proxy (`/json/list`) names the Hermes page to connect to.
pub struct HermesProbe {
    latest: Arc<Mutex<Option<FunctionWindow>>>,
}

fn connect(metro: &str) -> Result<cdp::Cdp, String> {
    let (host, port) = metro.rsplit_once(':').ok_or("--functions-from wants host:port")?;
    let pages = cdp::json_endpoint(host, port.parse().map_err(|_| "bad port")?, "/json/list")?;
    let url = pages.as_array().and_then(|all| all.iter().find_map(|p| p["webSocketDebuggerUrl"].as_str())).ok_or("no debuggable page")?;
    cdp::Cdp::connect_with_origin(url, Some(&format!("http://{metro}")))
}

fn window(cdp: &cdp::Cdp) -> Result<FunctionWindow, String> {
    let from_ms = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
    cdp.call("Profiler.start", serde_json::json!({}))?;
    waits::pace("Hermes CPU profile sampling window", WINDOW);
    let stopped = cdp.call("Profiler.stop", serde_json::json!({}))?;
    let profile: CpuProfile = serde_json::from_value(stopped["profile"].clone()).map_err(|e| e.to_string())?;
    Ok(FunctionWindow { from_ms, top: top_functions(&profile, TOP_FUNCTIONS) })
}

impl HermesProbe {
    pub fn start(metro: &str) -> Self {
        let latest = Arc::new(Mutex::new(None));
        let (shared, metro) = (Arc::clone(&latest), metro.to_string());
        std::thread::spawn(move || loop {
            match waits::retry("Hermes inspector connection", waits::Backoff { first: RETRY, longest: RETRY, attempts: u32::MAX }, || connect(&metro)) {
                Ok(cdp) => while let Ok(done) = window(&cdp) {
                    if let Ok(mut slot) = shared.lock() {
                        *slot = Some(done);
                    }
                },
                Err(error) => eprintln!("{}", serde_json::json!({ "warn": "hermes profiler not connected", "error": error.to_string() })),
            }
        });
        Self { latest }
    }
}

impl FunctionProbe for HermesProbe {
    fn drain(&self) -> Option<FunctionWindow> {
        self.latest.lock().ok().and_then(|mut slot| slot.take())
    }
}
