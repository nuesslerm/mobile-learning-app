use crate::domain::sample::Sample;
use crate::domain::summary::summarize;
use crate::domain::ports::{FunctionProbe, HostProbe, SampleStore};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use tiny_http::{Header, Method, Request, Response, Server};

const POLL_WAIT: Duration = Duration::from_secs(15);
const TOP_FUNCTIONS: usize = 15;

fn header(name: &str, value: &str) -> Header {
    Header::from_bytes(name.as_bytes(), value.as_bytes()).expect("static header")
}

/// What the app could not measure itself, filled in from outside it: CPU and memory from the host, function time from the profiler.
#[derive(Default, Clone)]
pub struct Probes {
    pub host: Option<Arc<dyn HostProbe>>,
    pub functions: Option<Arc<dyn FunctionProbe>>,
}

fn fill(mut samples: Vec<Sample>, probes: &Probes) -> Vec<Sample> {
    let reading = probes.host.as_ref().and_then(|p| p.read());
    let mut window = probes.functions.as_ref().and_then(|p| p.drain());
    for sample in &mut samples {
        if let Some(reading) = reading {
            if sample.cpu == 0.0 { sample.cpu = reading.cpu.unwrap_or(0.0); }
            if sample.mem_mb == 0.0 { sample.mem_mb = reading.mem_mb; }
        }
        if sample.top.is_empty() {
            if let Some(window) = window.take() {
                sample.top = window.top;
                sample.top_from = window.from_ms;
            }
        }
    }
    samples
}

fn content_type(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()) {
        Some("html") => "text/html; charset=utf-8",
        Some("js") => "text/javascript",
        Some("css") => "text/css",
        Some("json") => "application/json",
        Some("svg") => "image/svg+xml",
        _ => "application/octet-stream",
    }
}

/// A file under `site`, never above it.
fn site_file(site: &Path, url_path: &str) -> Option<PathBuf> {
    let relative = url_path.trim_start_matches('/');
    let relative = if relative.is_empty() { "index.html" } else { relative };
    if Path::new(relative).components().any(|c| !matches!(c, std::path::Component::Normal(_))) {
        return None;
    }
    let file = site.join(relative);
    file.is_file().then_some(file)
}

fn handle(mut request: Request, store: &dyn SampleStore, site: Option<&Path>, probes: &Probes) {
    let path = request.url().split('?').next().unwrap_or("/").to_string();
    let json = |body: String| Response::from_string(body).with_header(header("Content-Type", "application/json")).with_header(header("Access-Control-Allow-Origin", "*"));
    let _ = match (request.method().clone(), path.as_str()) {
        (Method::Post, "/samples") => {
            let mut body = String::new();
            let parsed = request.as_reader().read_to_string(&mut body).map_err(|e| e.to_string())
                .and_then(|_| serde_json::from_str::<Vec<Sample>>(&body).map_err(|e| e.to_string()))
                .and_then(|samples| store.append(fill(samples, probes)));
            match parsed {
                Ok(()) => request.respond(json(r#"{"ok":true}"#.into())),
                Err(error) => request.respond(json(serde_json::json!({ "ok": false, "error": error }).to_string()).with_status_code(400)),
            }
        }
        (Method::Get, "/export.json") => request.respond(json(serde_json::to_string(&store.all()).unwrap_or_default())),
        (Method::Get, "/summary.json") => request.respond(json(serde_json::to_string(&summarize(&store.all(), TOP_FUNCTIONS)).unwrap_or_default())),
        (Method::Post, "/clear") => { store.clear(); request.respond(json(r#"{"ok":true}"#.into())) }
        (Method::Get, "/poll") => {
            let from = request.url().split("from=").nth(1).and_then(|v| v.split('&').next()).and_then(|v| v.parse().ok()).unwrap_or(0);
            request.respond(json(serde_json::to_string(&store.wait_from(from, POLL_WAIT)).unwrap_or_default()))
        }
        (Method::Get, _) => match site.and_then(|dir| site_file(dir, &path)) {
            Some(file) => match std::fs::File::open(&file) {
                Ok(open) => request.respond(Response::from_file(open).with_header(header("Content-Type", content_type(&file)))),
                Err(_) => request.respond(Response::from_string("unreadable").with_status_code(500)),
            },
            None => request.respond(Response::from_string("no dashboard is being served; run `wf perf stream --site <dist>`").with_status_code(404)),
        },
        (Method::Options, _) => request.respond(Response::empty(204).with_header(header("Access-Control-Allow-Origin", "*")).with_header(header("Access-Control-Allow-Headers", "*"))),
        _ => request.respond(Response::from_string("not found").with_status_code(404)),
    };
}

/// Serves until the process ends; one thread per connection, since an event stream holds its connection open.
pub fn serve(addr: &str, store: Arc<dyn SampleStore>, site: Option<PathBuf>, probes: Probes) -> Result<(), String> {
    let server = Server::http(addr).map_err(|e| e.to_string())?;
    for request in server.incoming_requests() {
        let store = Arc::clone(&store);
        let site = site.clone();
        let probes = probes.clone();
        std::thread::spawn(move || handle(request, store.as_ref(), site.as_deref(), &probes));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::ports::FunctionWindow;
    use crate::domain::sample::FunctionTime;
    use std::sync::Mutex;

    struct OneWindow(Mutex<Option<FunctionWindow>>);
    impl FunctionProbe for OneWindow {
        fn drain(&self) -> Option<FunctionWindow> {
            self.0.lock().unwrap().take()
        }
    }

    #[test]
    fn given_a_profiling_window_when_a_sample_arrives_then_it_carries_the_top_and_where_the_window_began() {
        let window = FunctionWindow { from_ms: 5_000, top: vec![FunctionTime { name: "f".into(), self_ms: 3.0 }] };
        let probes = Probes { host: None, functions: Some(Arc::new(OneWindow(Mutex::new(Some(window))))) };
        let filled = fill(vec![Sample { t: 8_000, ..Sample::default() }, Sample { t: 9_000, ..Sample::default() }], &probes);
        assert_eq!((filled[0].top_from, filled[0].top.len(), filled[1].top.len()), (5_000, 1, 0));
    }
}
