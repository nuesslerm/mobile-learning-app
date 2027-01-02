use crate::support::{call_at, chromium_gate, daemon_url, http_get, repo_root, require_browser, run_wf, BrowserSession, RunOpts, RunResult};
use serde_json::{json, Value};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

pub(super) fn parse(text: &str) -> Value {
    serde_json::from_str(text).unwrap_or_else(|e| panic!("json {text:?}: {e}"))
}

/// A verb's one JSON line with its timing zeroed.
pub(super) fn line(r: &RunResult) -> Value {
    let mut v = parse(r.stdout.trim());
    if v.get("ms").is_some() {
        v["ms"] = json!(0);
    }
    v
}

pub(super) fn browser_session(prefix: &str, page_server: &str) -> BrowserSession {
    require_browser();
    BrowserSession::start(prefix, page_server)
}

pub(super) fn serve_page(page: &str) -> String {
    format!("const http = require('node:http'); const page = {}; const s = http.createServer((q, r) => {{ r.writeHead(200, {{ 'content-type': 'text/html' }}); r.end(page); }}); s.listen(0, '127.0.0.1', () => console.log(s.address().port));", json!(page))
}

/// A Chromium someone else launched, a repo and a registry; the daemon's `open` with a `cdpEndpoint` attaches it (the RPC
/// the cookie-capture service calls).
pub(super) struct Attached {
    _root: tempfile::TempDir,
    pub(super) repo: PathBuf,
    pub(super) reg_dir: PathBuf,
    pub(super) endpoint: String,
    chrome: Child,
    _gate: crate::support::ChromiumGate,
}

impl Attached {
    pub(super) fn start() -> Attached {
        require_browser();
        let gate = chromium_gate();
        let chromium = wf_harness::testing::find_chromium().expect("an installed Chromium binary");
        let root = tempfile::Builder::new().prefix("wf-flow-browser-attach-").tempdir().unwrap();
        let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let chrome = Command::new(chromium)
            .args(["--headless=new", "--no-sandbox", "--disable-gpu", "--disable-dev-shm-usage", &format!("--remote-debugging-port={port}"), &format!("--user-data-dir={}", root.path().join("profile").display()), "--no-first-run", "about:blank"])
            .stdout(Stdio::null())
            .stderr(std::fs::File::create(root.path().join("chromium.log")).expect("a log file for Chromium"))
            .spawn()
            .expect("start Chromium");
        let ready = waits::wait_until("Chromium opened its DevTools port", Duration::from_secs(30), || (TcpStream::connect(("127.0.0.1", port)).is_ok() && http_get(&format!("127.0.0.1:{port}"), "/json/version").0 == 200).then_some(())).is_ok();
        assert!(ready, "Chromium did not open its DevTools port");
        let (repo, reg_dir) = (root.path().join("repo"), root.path().join("reg"));
        std::fs::create_dir(&repo).unwrap();
        std::fs::create_dir(&reg_dir).unwrap();
        assert!(Command::new("git").args(["init", "-q", "-b", "main"]).current_dir(&repo).status().unwrap().success());
        std::fs::create_dir_all(repo.join("tooling/browser-harness")).unwrap();
        std::os::unix::fs::symlink(repo_root().join("tooling/browser-harness/dist"), repo.join("tooling/browser-harness/dist")).unwrap();
        Attached { _root: root, repo, reg_dir, endpoint: format!("http://127.0.0.1:{port}"), chrome, _gate: gate }
    }

    fn wf_env(&self, args: &[&str], env: &[(&str, &str)]) -> RunResult {
        let mut full = vec!["browser"];
        full.extend_from_slice(args);
        let mut opts = RunOpts::default().cwd(&self.repo).timeout(Duration::from_secs(60)).env("WF_REGISTRY_DIR", &self.reg_dir.display().to_string());
        for (key, value) in env {
            opts = opts.env(key, value);
        }
        run_wf(&full, &opts)
    }

    pub(super) fn wf(&self, args: &[&str]) -> RunResult {
        self.wf_env(args, &[])
    }

    /// The daemon (`wf browser start` when none runs, in `env`), as @lib/browser-client finds it.
    pub(super) fn daemon(&self, env: &[(&str, &str)]) -> String {
        if let Some(url) = daemon_url(&self.reg_dir) {
            return url;
        }
        let started = self.wf_env(&[&["start", "--json"][..]].concat(), env);
        parse(started.stdout.trim().lines().last().unwrap_or_default())["result"]["url"].as_str().expect("start names the daemon's url").to_string()
    }

    pub(super) fn call(&self, method: &str, mut args: Value) -> Result<Value, String> {
        if args.get("name").is_none() && !matches!(method, "list" | "tailnetForward") {
            args["name"] = json!("a");
        }
        call_at(&self.daemon(&[]), method, args)
    }

    pub(super) fn rpc(&self, method: &str, args: Value) -> Value {
        self.call(method, args.clone()).unwrap_or_else(|e| panic!("{method} {args}: {e}"))
    }

    pub(super) fn open_in(&self, env: &[(&str, &str)]) -> Result<Value, String> {
        call_at(&self.daemon(env), "open", json!({ "name": "a", "devicePreset": "iphone-15-pro", "orientation": "portrait", "colorScheme": "system", "frame": "screen", "cdpEndpoint": self.endpoint }))
    }

    pub(super) fn open(&self) -> Result<Value, String> {
        self.open_in(&[])
    }

    pub(super) fn go(&self, url: &str) -> Result<Value, String> {
        self.call("navigate", json!({ "url": url }))
    }

    /// The page's value of `expression` as the eval RPC answers it: a JSON text.
    pub(super) fn eval(&self, expression: &str) -> String {
        self.rpc("eval", json!({ "expression": expression }))["result"].as_str().unwrap_or_default().to_string()
    }

    pub(super) fn eval_json(&self, expression: &str) -> Value {
        parse(parse(&self.eval(expression)).as_str().expect("a JSON text"))
    }

    /// `window.log` as `[kind, x, y]` rows.
    pub(super) fn events(&self) -> Vec<(String, f64, f64)> {
        parse(&self.eval("window.log")).as_array().unwrap().iter().map(|e| (e[0].as_str().unwrap().to_string(), e[1].as_f64().unwrap_or(f64::NAN), e[2].as_f64().unwrap_or(f64::NAN))).collect()
    }
}

impl Drop for Attached {
    fn drop(&mut self) {
        if std::thread::panicking() {
            let log = std::fs::read_to_string(self._root.path().join("chromium.log")).unwrap_or_default();
            let tail: Vec<&str> = log.lines().rev().take(30).collect();
            eprintln!("chromium.log tail (newest first):\n{}", tail.join("\n"));
        }
        self.wf(&["stop"]);
        let _ = self.chrome.kill();
        let _ = self.chrome.wait();
    }
}
