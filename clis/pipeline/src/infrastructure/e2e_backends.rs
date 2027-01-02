//! The backends the e2e tests run against, started on the runner so no test reaches a deployed service: `wf test backends up` builds
//! (or takes a prebuilt) `rca-service` and `leetcode-backend-rs`, starts each detached on a loopback port, waits for its `/health`, and prints
//! one JSON with their urls, pids and the environment a test points at them with; `down` stops what the state file names.
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;
use wf_kit::args::{parse_spec, Positional, Spec};

const SPEC: Spec = Spec { values: &["only", "dir", "wait", "rca-port", "leetcode-port", "stt-port", "traces-port"], flags: &["no-build"], positional: Positional::Exactly(1), ..Spec::NONE };
const STATE: &str = "backends.json";
const DEFAULT_WAIT_S: u64 = 60;
const STOP_WAIT: Duration = Duration::from_secs(5);

/// How a backend's program is found and started.
#[derive(PartialEq)]
enum Kind {
    /// The receiver of `wf --performance`: it keeps the spans the backends after it and the app under test send in `<dir>/traces.sqlite`.
    Traces,
    /// A service of ours.
    Service,
    /// `rca-exec serve`, attached to the rca-service started before it: the executor that runs `opencode` for rca-service's model calls. It listens
    /// on nothing; it says `attached` when the service has accepted it.
    Exec,
    /// The faster-whisper sidecar (`backend/remote-chat-agent/stt/server.py`, run by STT_PYTHON or python3), for rca-service's transcription.
    Stt,
    /// A desktop a phone pairs with: the integration tests' chain (`clis/t3-serve/examples/chain.rs`), t3-serve over an rca service and executor of
    /// its own with a scripted Claude, so a chat answers with no model. It picks its port and says it, with the command that mints a pairing link.
    Desktop,
}

/// A backend: the target that builds it, the program that starts it, the variable that names a prebuilt one, and how it is asked if it is up.
struct Def {
    name: &'static str,
    kind: Kind,
    target: &'static str,
    program: &'static str,
    bin_env: &'static str,
    port_flag: &'static str,
    health: &'static str,
    /// Started by a bare `up` (the others only when `--only` names them).
    default: bool,
}

// the order is the start order: every backend sends its spans to traces, rca-service reads the url of stt, and rca-exec attaches to rca-service
const DEFS: [Def; 6] = [
    Def { name: "traces", kind: Kind::Traces, target: "", program: "traces", bin_env: "", port_flag: "traces-port", health: "", default: false },
    Def { name: "stt", kind: Kind::Stt, target: "", program: "stt", bin_env: "STT_SERVER", port_flag: "stt-port", health: "/health", default: false },
    Def { name: "rca-service", kind: Kind::Service, target: "crate-rca-service:build-native", program: "rca-service", bin_env: "RCA_SERVICE_BIN", port_flag: "rca-port", health: "/health", default: true },
    Def { name: "rca-exec", kind: Kind::Exec, target: "crate-rca-exec:build-native", program: "rca-exec", bin_env: "RCA_EXEC_BIN", port_flag: "", health: "", default: false },
    Def { name: "leetcode-backend", kind: Kind::Service, target: "crate-leetcode-backend-rs:build-native", program: "leetcode-backend-rs", bin_env: "LEETCODE_BACKEND_BIN", port_flag: "leetcode-port", health: "/health", default: true },
    Def { name: "agent-desktop", kind: Kind::Desktop, target: "crate-t3-serve:build-native", program: "chain", bin_env: "AGENT_DESKTOP_BIN", port_flag: "", health: "/.well-known/t3/environment", default: false },
];

/// What the scripted Claude of `agent-desktop` answers every message with (`e2e/rca-native.lua` waits for it).
const DESKTOP_REPLY: &str = "Hello from the scripted agent";
/// Where the targets leave the programs.
const BUILT: &str = ".agents/tmp/native-bins";
/// What the desktop's chain starts, by the variable that names it; its own target and those of the two services build them.
const DESKTOP_PROGRAMS: [(&str, &str); 3] = [("T3_SERVE_BIN", "t3-serve"), ("RCA_SERVICE_BIN", "rca-service"), ("RCA_EXEC_BIN", "rca-exec")];
/// The workspace rca-service's asks run at, and the one `rca-exec` attaches as.
const EXEC_WORKSPACE: &str = "e2e";

fn fail(error: impl Into<String>, next: &str) -> i32 {
    println!("{}", json!({ "ok": false, "error": error.into(), "next": next }));
    1
}

/// `wf test backends up|down`: the words after `backends`.
pub fn run(args: &[String]) -> i32 {
    let Some(p) = parse_spec(args, &SPEC) else { return 2 };
    let dir = p.val("dir").map(PathBuf::from).unwrap_or_else(|| wf_kit::root::repo_root().join(".agents/tmp/e2e-backends"));
    match p.positional[0].as_str() {
        "up" => up(&p, &dir),
        "down" => down(&dir),
        other => fail(format!("unknown action '{other}'"), "wf test backends up|down"),
    }
}

fn up(p: &wf_kit::args::Parsed, dir: &Path) -> i32 {
    let wanted: Vec<&str> = p.val("only").map(|v| v.split(',').map(str::trim).filter(|s| !s.is_empty()).collect()).unwrap_or_else(|| DEFS.iter().filter(|d| d.default).map(|d| d.name).collect());
    if let Some(bad) = wanted.iter().find(|w| !DEFS.iter().any(|d| d.name == **w)) {
        return fail(format!("unknown backend '{bad}'"), "wf test backends up [--only traces,stt,rca-service,rca-exec,leetcode-backend,agent-desktop]");
    }
    if let Some(state) = read_state(dir) {
        let alive: Vec<String> = recorded(&state).into_iter().filter(is_ours).map(|r| format!("{} (pid {})", r.name, r.pid)).collect();
        if !alive.is_empty() {
            return fail(format!("backends are already up: {}", alive.join(", ")), "wf test backends down");
        }
    }
    let wait = Duration::from_secs(p.val("wait").and_then(|w| w.parse().ok()).unwrap_or(DEFAULT_WAIT_S));
    if let Err(e) = std::fs::create_dir_all(dir) {
        return fail(format!("{}: {e}", dir.display()), "pass --dir <writable dir>");
    }
    let defs: Vec<&Def> = DEFS.iter().filter(|d| wanted.contains(&d.name)).collect();
    if !p.flag("no-build") {
        if let Err(error) = build(&defs) {
            return fail(error, "wf run <the target named above>");
        }
    }
    let mut started: Vec<Value> = Vec::new();
    for def in defs {
        match start_one(def, p, dir, wait, &started) {
            Ok(entry) => started.push(entry),
            Err(error) => {
                stop_all(&started.iter().filter_map(as_recorded).collect::<Vec<_>>());
                return fail(error, "wf test backends up --no-build (with RCA_SERVICE_BIN / LEETCODE_BACKEND_BIN naming a built binary) or check the log named above");
            }
        }
    }
    let out = json!({ "ok": true, "dir": dir.display().to_string(), "backends": started });
    if let Err(e) = write_state(dir, &out) {
        stop_all(&started.iter().filter_map(as_recorded).collect::<Vec<_>>());
        return fail(format!("{}: {e}", dir.join(STATE).display()), "pass --dir <writable dir>");
    }
    println!("{out}");
    0
}

fn start_one(def: &Def, p: &wf_kit::args::Parsed, dir: &Path, wait: Duration, peers: &[Value]) -> Result<Value, String> {
    let port = || match p.val(def.port_flag) {
        Some(v) => v.parse::<u16>().map_err(|_| format!("--{} wants a port number, got '{v}'", def.port_flag)),
        None => free_port(),
    };
    if def.kind == Kind::Traces {
        return start_traces(def, port()?, dir, wait);
    }
    let bin = binary(def)?;
    if def.kind == Kind::Desktop {
        return start_desktop(def, &bin, dir, wait, peers);
    }
    if def.kind == Kind::Exec {
        return start_exec(def, &bin, dir, wait, peers);
    }
    let port = port()?;
    let home = dir.join(format!("{}-home", def.name));
    std::fs::create_dir_all(&home).map_err(|e| format!("{}: {e}", home.display()))?;
    let (server_env, consumer_env) = environment(def, port, &home, peers)?;
    let log = dir.join(format!("{}.log", def.name));
    let log_file = std::fs::File::create(&log).map_err(|e| format!("{}: {e}", log.display()))?;
    let mut command = match def.kind {
        Kind::Service => Command::new(&bin),
        Kind::Stt => {
            let mut c = Command::new(std::env::var_os("STT_PYTHON").filter(|v| !v.is_empty()).unwrap_or_else(|| "python3".into()));
            c.arg(&bin);
            c
        }
        Kind::Traces | Kind::Desktop | Kind::Exec => unreachable!("each has its own start"),
    };
    command.env_clear().env("PATH", std::env::var_os("PATH").unwrap_or_default()).env("HOME", &home).current_dir(&home).envs(server_env.iter().map(|(k, v)| (k.as_str(), v.as_str()))).envs(spans_to(peers));
    // its own process group, so `down` stops it with whatever it started and it outlives this command
    command.process_group(0).stdin(Stdio::null()).stdout(log_file.try_clone().map_err(|e| e.to_string())?).stderr(log_file);
    let mut child = waits::spawn(&mut command).map_err(|e| format!("cannot start {}: {e}", bin.display()))?;
    let pid = child.id();
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let answered = waits::wait_until("the backend answers /health", wait, || {
        if let Ok(Some(status)) = child.try_wait() {
            return Some(Err(status));
        }
        health(addr, def.health).then_some(Ok(()))
    });
    match answered {
        Ok(Ok(())) => {}
        Ok(Err(status)) => return Err(format!("{} ended with {status} before /health answered; log {}:\n{}", def.name, log.display(), tail(&log))),
        Err(_) => {
            kill_group(pid, true);
            let _ = child.wait();
            return Err(format!("{} did not answer /health within {}s; log {}:\n{}", def.name, wait.as_secs(), log.display(), tail(&log)));
        }
    }
    let url = format!("http://127.0.0.1:{port}");
    Ok(json!({
        "name": def.name, "url": url, "host": "127.0.0.1", "port": port, "pid": pid, "health": format!("{url}{}", def.health),
        "bin": bin.display().to_string(), "log": log.display().to_string(),
        "env": consumer_env.into_iter().map(|(k, v)| (k, Value::String(v))).collect::<serde_json::Map<String, Value>>(),
    }))
}

/// Where a backend sends its spans: the receiver started before it, if one was.
fn spans_to(peers: &[Value]) -> Option<(&'static str, &str)> {
    let traces = peers.iter().find(|p| p["name"] == "traces")?;
    Some(("WF_PERFORMANCE_ENDPOINT", traces["url"].as_str()?))
}

/// A started backend that said it is ready, and the line it said it with.
struct Ready {
    pid: u32,
    said: Value,
    log: PathBuf,
}

/// Starts `command` detached, with what it says and what it logs in `dir`, and waits for the JSON line that means it is ready.
fn start_until_it_says(def: &Def, mut command: Command, dir: &Path, wait: Duration, ready: impl Fn(&Value) -> bool) -> Result<Ready, String> {
    let log = dir.join(format!("{}.log", def.name));
    let said = dir.join(format!("{}.json", def.name));
    let open = |path: &Path| std::fs::File::create(path).map_err(|e| format!("{}: {e}", path.display()));
    command.process_group(0).stdin(Stdio::null()).stdout(open(&said)?).stderr(open(&log)?);
    let mut child = waits::spawn(&mut command).map_err(|e| format!("cannot start {}: {e}", command.get_program().to_string_lossy()))?;
    let pid = child.id();
    let answer = waits::wait_until("the backend says it is ready", wait, || {
        if let Ok(Some(status)) = child.try_wait() {
            return Some(Err(status));
        }
        let text = std::fs::read_to_string(&said).unwrap_or_default();
        text.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()).find(|v| ready(v)).map(Ok)
    });
    match answer {
        Ok(Ok(line)) => Ok(Ready { pid, said: line, log }),
        Ok(Err(status)) => Err(format!("{} ended with {status} before it was ready; log {}:\n{}\n{}", def.name, log.display(), tail(&log), tail(&said))),
        Err(_) => {
            kill_group(pid, true);
            let _ = child.wait();
            Err(format!("{} was not ready within {}s; log {}:\n{}\n{}", def.name, wait.as_secs(), log.display(), tail(&log), tail(&said)))
        }
    }
}

/// Starts the receiver on an empty database, which is also how `ps` tells it from another one.
fn start_traces(def: &Def, port: u16, dir: &Path, wait: Duration) -> Result<Value, String> {
    let db = dir.join("traces.sqlite");
    if db.exists() {
        std::fs::remove_file(&db).map_err(|e| format!("{}: {e}", db.display()))?;
    }
    let mut command = wf_kit::performance::runner();
    command.args(["--serve", "--port", &port.to_string(), "--db"]).arg(&db);
    let Ready { pid, said, log } = start_until_it_says(def, command, dir, wait, |v| v["endpoint"].is_string())?;
    let db = db.display().to_string();
    Ok(json!({
        "name": def.name, "url": said["endpoint"], "host": "127.0.0.1", "port": port, "pid": pid, "bin": db, "db": db, "log": log.display().to_string(),
        "env": { "EXPO_PUBLIC_TRACE_LOOPBACK_URL": said["endpoint"] },
    }))
}

/// Starts the desktop and waits for the line it says when it listens. It keeps the caller's environment.
fn start_desktop(def: &Def, bin: &Path, dir: &Path, wait: Duration, peers: &[Value]) -> Result<Value, String> {
    let mut command = Command::new(bin);
    command.args(["--claude-says", DESKTOP_REPLY, "--stay"]).envs(spans_to(peers));
    for (var, program) in DESKTOP_PROGRAMS {
        if named(var).is_none() {
            command.env(var, built(program));
        }
    }
    let Ready { pid, said: listening, log } = start_until_it_says(def, command, dir, wait, |v| v["addr"].is_string())?;
    let addr: SocketAddr = listening["addr"].as_str().and_then(|a| a.parse().ok()).ok_or_else(|| format!("{} said no address: {listening}", def.name))?;
    if !health(addr, def.health) {
        kill_group(pid, true);
        return Err(format!("{} listens on {addr} but {} does not answer; log {}:\n{}", def.name, def.health, log.display(), tail(&log)));
    }
    let url = format!("http://{addr}");
    Ok(json!({
        "name": def.name, "url": url, "host": addr.ip().to_string(), "port": addr.port(), "pid": pid, "health": format!("{url}{}", def.health),
        "bin": bin.display().to_string(), "log": log.display().to_string(), "env": {},
        // the command that mints a pairing link on this desktop; `--base-url <url>` makes the link one a phone on this machine opens
        "mint": listening["mint"], "reply": DESKTOP_REPLY,
    }))
}

/// Starts the executor and waits for the `attached` line it prints once rca-service has accepted it. Its root is rca-service's own home, so the
/// directory of the service's asks (`RCA_ASK_ROOT`) is inside it. The provider key reaches opencode through the executor's environment only.
fn start_exec(def: &Def, bin: &Path, dir: &Path, wait: Duration, peers: &[Value]) -> Result<Value, String> {
    let service = peers.iter().find(|p| p["name"] == "rca-service").ok_or("rca-exec attaches to rca-service: start it too (--only rca-service,rca-exec)")?;
    let url = service["url"].as_str().ok_or("rca-service has no url")?;
    let bearer = service["env"]["CHAT_AGENT_API_SECRET"].as_str().ok_or("rca-service names no CHAT_AGENT_API_SECRET")?;
    let key = std::env::var("OPENCODE_GO_API_KEY").ok().filter(|v| !v.is_empty()).ok_or("rca-exec needs OPENCODE_GO_API_KEY in its environment")?;
    let root = dir.join("rca-service-home");
    let home = dir.join(format!("{}-home", def.name));
    std::fs::create_dir_all(&home).map_err(|e| format!("{}: {e}", home.display()))?;
    let config = wf_kit::root::repo_root().join("infra/rca-exec/opencode-config.json");
    let mut command = Command::new(bin);
    command.args(["serve", "--rca-url", url, "--workspace", EXEC_WORKSPACE, "--root"]).arg(&root).arg("--worktree-base").arg(home.join("worktrees")).arg("--reconnect");
    command.env_clear().env("PATH", std::env::var_os("PATH").unwrap_or_default()).env("HOME", &home).current_dir(&home);
    command.env("CHAT_AGENT_API_SECRET", bearer).env("OPENCODE_API_KEY", key).env("OPENCODE_CONFIG", config).env("npm_config_cache", home.join("npm-cache")).envs(spans_to(peers));
    let Ready { pid, log, .. } = start_until_it_says(def, command, dir, wait, |v| v["event"] == "attached")?;
    Ok(json!({ "name": def.name, "url": url, "pid": pid, "bin": bin.display().to_string(), "log": log.display().to_string(), "env": {} }))
}

/// The server's own environment and the one a test (or an app export) points at it with. Secrets are made for this run alone.
type EnvPairs = Vec<(String, String)>;

fn environment(def: &Def, port: u16, home: &Path, peers: &[Value]) -> Result<(EnvPairs, EnvPairs), String> {
    let s = |k: &str, v: String| (k.to_string(), v);
    let url = format!("http://127.0.0.1:{port}");
    let peer_url = |name: &str| peers.iter().find(|p| p["name"] == name).and_then(|p| p["url"].as_str().map(str::to_string));
    Ok(match def.name {
        "stt" => (vec![s("PORT", port.to_string()), s("STT_MODEL", std::env::var("STT_MODEL").ok().filter(|v| !v.is_empty()).unwrap_or_else(|| "tiny.en".into()))], vec![s("STT_URL", format!("{url}/transcribe"))]),
        "rca-service" => {
            let secret = random_hex();
            let mut server = vec![
                s("PORT", port.to_string()),
                s("CHAT_AGENT_API_SECRET", secret.clone()),
                s("RCA_EXEC_ROOT", home.display().to_string()),
                s("RCA_PROVIDERS_ROOT", home.join("providers").display().to_string()),
                s("RCA_ASK_ROOT", home.join("asks").display().to_string()),
                s("RCA_LEDGER_FILE", home.join("ledger.json").display().to_string()),
            ];
            // the executor that answers asks and runs opencode attaches under this workspace (when `rca-exec` is started)
            server.push(s("RCA_ASK_EXECUTOR", EXEC_WORKSPACE.into()));
            // the speech sidecar: the one started just before (--only), else the caller's environment
            if let Some(u) = peer_url("stt") {
                server.push(s("STT_URL", format!("{u}/transcribe")));
            }
            let consumer = vec![
                s("RCA_HOST", "127.0.0.1".into()),
                s("RCA_PORT", port.to_string()),
                s("CHAT_AGENT_API_SECRET", secret),
                s("WF_TAILNET_SOCKS", String::new()),
                s("SECRETS_BACKEND", secrets::VAULT.into()),
                s("EXPO_PUBLIC_AGENT_BASE_URL", url),
            ];
            (server, consumer)
        }
        _ => {
            // a fixed bearer when the caller names one: an EAS Update baked it in before this backend started
            let bearer = std::env::var("E2E_LEETCODE_BEARER").ok().filter(|v| !v.is_empty()).unwrap_or_else(random_hex);
            let server = vec![
                s("PORT", port.to_string()),
                s("GIT_COMMIT", ci_host::job::commit().unwrap_or_else(|| "e2e".into())),
                s("LEETCODE_BACKEND_SESSION_FILE", home.join("session.json").display().to_string()),
                // nothing listens there: the capture tool is not part of the e2e
                s("LEETCODE_CAPTURE_TOOL_BASE_URL", "http://127.0.0.1:9".into()),
                s("LEETCODE_CAPTURE_TRIGGER_SECRET", random_hex()),
                s("LEETCODE_BACKEND_ADMIN_SECRET", random_hex()),
                s("VM_GATEWAY_AUTH_SEED", bearer.clone()),
            ];
            let consumer = vec![s("EXPO_PUBLIC_LEETCODE_BACKEND_BASE_URL", url), s("EXPO_PUBLIC_LEETCODE_BACKEND_TOKEN", bearer)];
            (server, consumer)
        }
    })
}

fn named(var: &str) -> Option<PathBuf> {
    std::env::var_os(var).filter(|v| !v.is_empty()).map(PathBuf::from)
}

fn built(program: &str) -> PathBuf {
    wf_kit::root::repo_root().join(BUILT).join(program)
}

/// Builds what the backends start and no variable names, or restores it when these sources were built before.
fn build(defs: &[&Def]) -> Result<(), String> {
    let desktop = defs.iter().any(|d| d.kind == Kind::Desktop && named(d.bin_env).is_none());
    let wanted = |d: &&Def| !d.target.is_empty() && named(d.bin_env).is_none() && (defs.iter().any(|w| w.name == d.name) || desktop && DESKTOP_PROGRAMS.iter().any(|(var, _)| *var == d.bin_env));
    let ids: Vec<String> = DEFS.iter().filter(wanted).map(|d| d.target.to_string()).collect();
    wf_run::prepare(&wf_kit::root::repo_root(), wf_run::Request { ids: &ids, ..Default::default() })
}

fn binary(def: &Def) -> Result<PathBuf, String> {
    if let Some(path) = named(def.bin_env) {
        return if path.is_file() { Ok(path) } else { Err(format!("{}={} is no file", def.bin_env, path.display())) };
    }
    let path = if def.kind == Kind::Stt { wf_kit::root::repo_root().join("backend/remote-chat-agent/stt/server.py") } else { built(def.program) };
    if path.is_file() { Ok(path) } else { Err(format!("{} is no file (name a built one in {})", path.display(), def.bin_env)) }
}

fn free_port() -> Result<u16, String> {
    TcpListener::bind("127.0.0.1:0").and_then(|l| l.local_addr()).map(|a| a.port()).map_err(|e| format!("no free loopback port: {e}"))
}

fn random_hex() -> String {
    let mut bytes = [0u8; 16];
    std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut bytes)).expect("/dev/urandom");
    hex::encode(bytes)
}

/// `GET <path>` answered 200.
fn health(addr: SocketAddr, path: &str) -> bool {
    let _span = wf_kit::performance::external("probe.http");
    let Ok(mut stream) = waits::connect(addr, Duration::from_secs(2)) else { return false };
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    if stream.write_all(format!("GET {path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n").as_bytes()).is_err() {
        return false;
    }
    let mut head = String::new();
    let _ = stream.take(64).read_to_string(&mut head);
    head.split(' ').nth(1) == Some("200")
}

fn tail(log: &Path) -> String {
    let text = std::fs::read_to_string(log).unwrap_or_default();
    let lines: Vec<&str> = text.lines().collect();
    lines[lines.len().saturating_sub(20)..].join("\n")
}

/// What the state file records of one backend.
struct Recorded {
    name: String,
    pid: u32,
    bin: String,
    log: Option<PathBuf>,
    secrets: Vec<String>,
}

fn as_recorded(entry: &Value) -> Option<Recorded> {
    Some(Recorded { name: entry["name"].as_str()?.to_string(), pid: u32::try_from(entry["pid"].as_u64()?).ok()?, bin: entry["bin"].as_str()?.to_string(), log: entry["log"].as_str().map(PathBuf::from), secrets: secrets_of(entry) })
}

/// The values a log must never show: the recorded env of the backend and the named bearer.
fn secrets_of(entry: &Value) -> Vec<String> {
    let env = entry["env"].as_object().into_iter().flat_map(|m| m.values()).filter_map(|v| v.as_str().map(str::to_string));
    env.chain(std::env::var("E2E_LEETCODE_BEARER").ok()).filter(|v| v.len() >= 8).collect()
}

fn recorded(state: &Value) -> Vec<Recorded> {
    state["backends"].as_array().map(|a| a.iter().filter_map(as_recorded).collect()).unwrap_or_default()
}

fn read_state(dir: &Path) -> Option<Value> {
    serde_json::from_str(&std::fs::read_to_string(dir.join(STATE)).ok()?).ok()
}

fn write_state(dir: &Path, state: &Value) -> std::io::Result<()> {
    use std::os::unix::fs::OpenOptionsExt;
    // it holds this run's secrets
    let mut file = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(dir.join(STATE))?;
    file.write_all(format!("{state}\n").as_bytes())
}

/// The command line of a process that has not ended.
fn command_line(pid: u32) -> Option<String> {
    let listed = waits::output(Command::new("ps").args(["-ww", "-o", "stat=,args=", "-p", &pid.to_string()]), Duration::from_secs(10)).ok()?;
    let listed = String::from_utf8_lossy(&listed.stdout).trim().to_string();
    let (state, command) = listed.split_once(char::is_whitespace)?;
    (!state.starts_with('Z')).then(|| command.trim().to_string())
}

/// Alive, and still the program that was started (a recycled pid is not ours to stop).
fn is_ours(r: &Recorded) -> bool {
    command_line(r.pid).is_some_and(|c| c.contains(&r.bin))
}

/// `is_ours`, or a process that is exiting: `ps` shows its bare name in brackets, and a stop that returns then reports a pid that is still listed.
fn still_there(r: &Recorded) -> bool {
    command_line(r.pid).is_some_and(|c| c.contains(&r.bin) || c.starts_with(['[', '(']))
}

fn kill_group(pid: u32, hard: bool) {
    use nix::sys::signal::{killpg, Signal};
    let _ = killpg(nix::unistd::Pid::from_raw(pid as i32), if hard { Signal::SIGKILL } else { Signal::SIGTERM });
}

/// Stops each one still ours, the last started first, so what a backend sends as it ends still finds the one it sends to: SIGTERM to its group,
/// SIGKILL when it is still there after the grace. Says how each ended, in start order.
fn stop_all(all: &[Recorded]) -> Vec<Value> {
    let mut stopped: Vec<Value> = all
        .iter()
        .rev()
        .map(|r| {
            let how = if !is_ours(r) {
                "gone"
            } else {
                kill_group(r.pid, false);
                let _ = waits::wait_until("the process group leaves", STOP_WAIT, || (!still_there(r)).then_some(()));
                if still_there(r) {
                    kill_group(r.pid, true);
                    "kill"
                } else {
                    "term"
                }
            };
            json!({ "name": r.name, "pid": r.pid, "how": how })
        })
        .collect();
    stopped.reverse();
    stopped
}

const LOG_TAIL_LINES: usize = 80;

/// The last lines of each backend's log in one block, secrets masked, before the backends stop and the run's files go.
fn print_log_tails(all: &[Recorded]) {
    for r in all {
        let Some(log) = &r.log else { continue };
        let text = String::from_utf8_lossy(&std::fs::read(log).unwrap_or_default()).into_owned();
        let lines: Vec<&str> = text.lines().collect();
        let hidden = |line: &&str| r.secrets.iter().fold(crate::infrastructure::ci_comment::redact(line, ""), |l, secret| l.replace(secret.as_str(), "[REDACTED]"));
        let tail: Vec<String> = lines[lines.len().saturating_sub(LOG_TAIL_LINES)..].iter().map(hidden).collect();
        println!("{}", ci_host::job::grouped(&format!("{} log (last {LOG_TAIL_LINES} lines)", r.name), &tail.join("\n")));
    }
}

fn down(dir: &Path) -> i32 {
    let state = read_state(dir).unwrap_or(Value::Null);
    let all = recorded(&state);
    print_log_tails(&all);
    let stopped = stop_all(&all);
    let _ = std::fs::remove_file(dir.join(STATE));
    println!("{}", json!({ "ok": true, "dir": dir.display().to_string(), "stopped": stopped }));
    0
}
