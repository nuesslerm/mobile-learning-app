use super::{text, Daemon, Res};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

type Reply = mpsc::Sender<Value>;

struct Call {
    method: String,
    args: Value,
    reply: Reply,
}

enum State {
    Opening,
    Ready(u64, Value),
    Closed,
}

struct Worker {
    name: String,
    state: Arc<Mutex<State>>,
    queue: mpsc::Sender<Call>,
    thread: JoinHandle<()>,
    closing: bool,
}

#[derive(Clone)]
struct Settings {
    url: String,
    screenshot_dir: PathBuf,
    shots: Arc<AtomicU32>,
    stopping: Arc<AtomicBool>,
    opens: Arc<AtomicU64>,
}

impl Settings {
    fn daemon(&self) -> Daemon {
        Daemon {
            url: self.url.clone(),
            screenshot_dir: self.screenshot_dir.clone(),
            shots: Arc::clone(&self.shots),
            stopping: Arc::clone(&self.stopping),
            browsers: Vec::new(),
            active: None,
        }
    }
}

pub(super) struct Devices {
    settings: Settings,
    global: Daemon,
    workers: Vec<Worker>,
    active: Option<String>,
    last_open: u64,
}

impl Devices {
    pub(super) fn new(url: String, screenshot_dir: PathBuf, stopping: Arc<AtomicBool>) -> Self {
        let settings = Settings {
            url,
            screenshot_dir,
            shots: Arc::default(),
            stopping,
            opens: Arc::default(),
        };
        Self {
            global: settings.daemon(),
            settings,
            workers: Vec::new(),
            active: None,
            last_open: 0,
        }
    }

    fn refresh(&mut self) {
        self.workers.retain(|worker| {
            !worker.thread.is_finished() && !matches!(*worker.state.lock().unwrap(), State::Closed)
        });
        let mut first = None;
        let mut active_found = false;
        for worker in &self.workers {
            if let State::Ready(opened, _) = &*worker.state.lock().unwrap() {
                first.get_or_insert(&worker.name);
                if *opened > self.last_open {
                    self.last_open = *opened;
                    self.active = Some(worker.name.clone());
                    active_found = true;
                }
                active_found |= self.active.as_ref() == Some(&worker.name);
            }
        }
        if !active_found {
            self.active = first.cloned();
        }
    }

    pub(super) fn status(&mut self) -> Value {
        self.refresh();
        let browsers = self.summaries();
        json!({ "activeBrowserName": self.active, "browserCount": browsers.len(), "browsers": browsers })
    }

    fn summaries(&self) -> Vec<Value> {
        self.workers
            .iter()
            .filter_map(|worker| {
                let state = worker.state.lock().unwrap();
                let State::Ready(_, summary) = &*state else {
                    return None;
                };
                let mut summary = summary.clone();
                summary["active"] = json!(self.active.as_ref() == Some(&worker.name));
                Some(summary)
            })
            .collect()
    }

    pub(super) fn call(&mut self, method: &str, mut args: Value, reply: Reply) {
        self.refresh();
        match method {
            "open" => {
                if let Err(error) = self.open(args, reply.clone()) {
                    answer(reply, Err(error));
                }
                return;
            }
            "list" => {
                answer(reply, Ok(json!(self.summaries())));
                return;
            }
            "tailnetForward" | "videoCheck" => {
                answer(reply, self.global.dispatch(method, &args));
                return;
            }
            "close" if text(&args, "name").is_none() => {
                let Some(name) = &self.active else {
                    answer(reply, Err("No active browser".into()));
                    return;
                };
                args["name"] = json!(name);
            }
            _ => {}
        }
        let Some(name) = text(&args, "name") else {
            answer(reply, self.global.dispatch(method, &args));
            return;
        };
        if let Some(worker) = self.workers.iter_mut().find(|worker| worker.name == name) {
            worker.closing |= method == "close";
            if let Err(error) = worker.queue.send(Call {
                method: method.into(),
                args,
                reply,
            }) {
                answer(error.0.reply, Err("Browser closed".into()));
            }
        } else {
            let known = self
                .workers
                .iter()
                .map(|worker| worker.name.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            answer(
                reply,
                Err(format!("No browser named \"{name}\" (known: {known})")),
            );
        }
    }

    fn open(&mut self, args: Value, reply: Reply) -> Res<()> {
        let name = text(&args, "name").ok_or("name is required")?.to_string();
        if self.workers.iter().any(|worker| worker.name == name) {
            return Err(format!("Browser \"{name}\" already exists"));
        }
        let (queue, calls) = mpsc::channel();
        let state = Arc::new(Mutex::new(State::Opening));
        let settings = self.settings.clone();
        let published = Arc::clone(&state);
        let thread = thread::Builder::new()
            .name("wf-browser-device".into())
            .spawn(move || {
                run(settings, published, calls, args, reply);
            })
            .map_err(|error| format!("cannot start browser worker: {error}"))?;
        self.workers.push(Worker {
            name,
            state,
            queue,
            thread,
            closing: false,
        });
        Ok(())
    }

    pub(super) fn reap(&mut self) {
        self.refresh();
        for worker in self.workers.iter_mut().filter(|worker| !worker.closing) {
            let closed_owner = {
                let state = worker.state.lock().unwrap();
                let State::Ready(_, summary) = &*state else {
                    continue;
                };
                let owner = summary["owner"]
                    .as_i64()
                    .map(|pid| pid as i32)
                    .or_else(|| worker.name.strip_prefix("run-")?.parse().ok());
                owner.is_some_and(|pid| {
                    nix::sys::signal::kill(nix::unistd::Pid::from_raw(pid), None).is_err()
                })
            };
            if closed_owner {
                worker.closing = true;
                let (reply, _) = mpsc::channel();
                let _ = worker.queue.send(Call {
                    method: "close".into(),
                    args: json!({ "name": worker.name }),
                    reply,
                });
            }
        }
    }

    pub(super) fn shutdown(self) {
        self.settings.stopping.store(true, Ordering::SeqCst);
        for worker in self.workers {
            drop(worker.queue);
            let _ = worker.thread.join();
        }
    }
}

fn answer(reply: Reply, result: Res<Value>) {
    let _ = reply.send(match result {
        Ok(result) => json!({ "ok": true, "result": result }),
        Err(error) => json!({ "ok": false, "error": error }),
    });
}

fn run(
    settings: Settings,
    shared: Arc<Mutex<State>>,
    calls: mpsc::Receiver<Call>,
    args: Value,
    reply: Reply,
) {
    let mut daemon = settings.daemon();
    let opened = daemon.dispatch("open", &args);
    let order = if let Ok(summary) = &opened {
        let order = settings.opens.fetch_add(1, Ordering::SeqCst) + 1;
        *shared.lock().unwrap() = State::Ready(order, summary.clone());
        order
    } else {
        *shared.lock().unwrap() = State::Closed;
        answer(reply, opened);
        return;
    };
    answer(reply, opened);
    while !settings.stopping.load(Ordering::SeqCst) {
        match calls.recv_timeout(Duration::from_millis(25)) {
            Ok(Call {
                method,
                args,
                reply,
            }) => {
                let result = daemon.dispatch(&method, &args);
                let summary = daemon.summaries().pop();
                let closed = summary.is_none();
                *shared.lock().unwrap() =
                    summary.map_or(State::Closed, |summary| State::Ready(order, summary));
                answer(reply, result);
                if closed {
                    break;
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
        daemon.tick();
    }
    daemon.shutdown();
    *shared.lock().unwrap() = State::Closed;
}
