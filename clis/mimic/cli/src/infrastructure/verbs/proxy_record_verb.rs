//! `wf mimic proxy record`: the loopback proxy as a recorder. It forwards what a client sends to the one upstream and, when the
//! run ends, writes what crossed as a replayable cassette set. Nothing is written before the sanitiser has seen all of it.
use super::proxy_session_verb::DeviceSession;
use super::proxy_verb::{capture_listen, serve_until, upstream_addr, upstream_public, Recorder};
use super::{fail, load_config, read_json, set_ref, tool, Done, Fail};
use crate::infrastructure::adapters::forward::{Forward, Setup};
use crate::infrastructure::adapters::proxy::{Options, Proxy, Sink};
use crate::infrastructure::adapters::tls::{upstream_config, Authority};
use crate::infrastructure::adapters::{conn, FsStore};
use mimic_core::cassette::Kind;
use mimic_core::ports::Store;
use mimic_core::rules::RuleSet;
use mimic_proxy_core::application::record::{default_rules, policy_for, record_with_timing, Meta, RULES_FILE};
use mimic_proxy_core::domain::host_policy::{gaps, HostPolicy};
use mimic_proxy_core::domain::sanitize::Policy;
use mimic_proxy_core::domain::traffic::Event;
use serde_json::json;
use std::fs::OpenOptions;
use std::io::Write;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::net::{IpAddr, SocketAddr};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use wf_kit::args::Parsed;

const NEXT: &str = "wf mimic proxy record --set <dir> --upstream http://127.0.0.1:<port>";
const EXPLICIT_NEXT: &str = "wf mimic proxy record --set <dir> --allow-host <host[:port]>,... --ca-out <file>";
const SET_TOML: &str = "# Recorded through `wf mimic proxy record`. Add a [reference] with its pin to stamp a recording of a pinned server as recorded.\nrules = \"rules.json\"\n";
/// What the T3 app sends on some runs and not on others: a subscription names where it resumes from, and its fallback, only when the app holds a snapshot.
const T3_REPLAY_TOML: &str = "\n[proxy.replay]\nignore_keys = [\"httpSnapshotFallback\", \"afterSequence\"]\n";

fn rules_of(p: &Parsed, set_dir: &Path) -> Result<RuleSet, Fail> {
    let file = set_dir.join(RULES_FILE);
    if file.is_file() {
        return read_json(&file, "rules");
    }
    match p.val("preset") {
        None | Some("default") => Ok(default_rules()),
        Some("t3") => Ok(mimic_core::presets::t3()),
        Some(other) => Err(fail(format!("--preset takes default or t3, not {other:?}"), "wf mimic proxy record --help")),
    }
}

/// The values the caller declares must never be written, read from the variables it names. No refusal names a value.
fn declared(p: &Parsed) -> Result<Vec<(String, String)>, Fail> {
    let names = p.val("secret-env").unwrap_or_default().split(',').filter(|n| !n.is_empty());
    names
        .map(|name| match std::env::var(name) {
            Ok(value) if !value.is_empty() => Ok((name.to_string(), value)),
            _ => Err(fail(format!("--secret-env names {name}, which is not set"), "export the variable, or drop it from --secret-env")),
        })
        .collect()
}

/// What of this machine must not be in a published set: the home, the temp directory, the host and the user name (in any
/// case), and what `--mask` adds. A name inside a tailnet is replaced by the core whatever it is.
pub(super) fn masks(p: &Parsed) -> Result<Vec<(String, String)>, Fail> {
    let mut out = Vec::new();
    if let Some(home) = std::env::var("HOME").ok().filter(|h| h.len() > 1) {
        out.push((home, "/fixture/home".to_string()));
    }
    let temp = std::env::temp_dir();
    for dir in [std::fs::canonicalize(&temp).ok(), Some(temp)].into_iter().flatten() {
        let text = dir.display().to_string();
        let text = text.trim_end_matches('/');
        if text.len() > 1 {
            out.push((text.to_string(), "/fixture/tmp".to_string()));
        }
    }
    let host = waits::output(&mut std::process::Command::new("hostname"), std::time::Duration::from_secs(120)).ok().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
    let user = std::env::var("USER").unwrap_or_default();
    for (name, stand_in) in [(host.as_str(), "fixture-host"), (host.split('.').next().unwrap_or_default(), "fixture-host"), (user.as_str(), "fixture-user")] {
        if name.len() >= 4 && !out.iter().any(|(have, _)| have == name) {
            out.push((name.to_string(), stand_in.to_string()));
        }
    }
    for pair in p.val("mask").unwrap_or_default().split(',').filter(|m| !m.is_empty()) {
        let Some((value, stand_in)) = pair.split_once('=').filter(|(value, _)| !value.is_empty()) else {
            return Err(fail("--mask takes <value>=<stand-in> pairs", "wf mimic proxy record --help"));
        };
        out.push((value.to_string(), stand_in.to_string()));
    }
    Ok(out)
}

fn meta(p: &Parsed, set_dir: &Path) -> Result<Meta, Fail> {
    let toml = set_dir.join("mimic.toml");
    let reference = if toml.is_file() { load_config(&toml)?.reference } else { None };
    let target = reference.map(|r| r.provenance().map_err(|e| fail(e, "fix the [reference] pin in mimic.toml"))).transpose()?;
    let pinned = target.as_ref().is_some_and(|t| t.pin_hash.is_some());
    Ok(Meta {
        kind: if pinned { Kind::Recorded } else { Kind::Authored },
        target: target.filter(|_| pinned),
        tool: tool(),
        recorded_at: Some(wf_kit::time::iso(wf_kit::time::now_ms())),
        recorded_on: p.val("recorded-on").map(String::from),
        source: p.val("source").map(String::from),
        note: (!pinned).then(|| "observed through a proxy with no pinned reference named: a fixture, not evidence of a reference".to_string()),
    })
}

/// The proxy a recording listens with: in front of one server, or as the explicit proxy of the approved hosts.
enum Listening {
    Reverse(Proxy, String),
    Explicit(Forward, Arc<Setup>),
}

impl Listening {
    fn addr(&self) -> SocketAddr {
        match self {
            Listening::Reverse(proxy, _) => proxy.addr(),
            Listening::Explicit(forward, _) => forward.addr(),
        }
    }

    fn live(&self) -> u32 {
        match self {
            Listening::Reverse(proxy, _) => proxy.live(),
            Listening::Explicit(forward, _) => forward.live(),
        }
    }

    /// What the proxy forwards to, as it is written down: a server, or the approved hosts.
    fn public(&self) -> String {
        match self {
            Listening::Reverse(_, public) => public.clone(),
            Listening::Explicit(_, setup) => setup.policy.approved.join(","),
        }
    }
}

/// The explicit proxy of `--allow-host`: a CA of its own, whose certificate (never a key) goes to `--ca-out` for the test
/// environment to trust.
fn explicit(p: &Parsed, hosts: &str, ca_out: Option<&Path>, listen: SocketAddr, client_ip: Option<IpAddr>, sink: Sink, stop: Arc<AtomicBool>) -> Result<Listening, Fail> {
    let Some(ca_out) = ca_out else {
        return Err(fail("--allow-host needs --ca-out <file>: where the test CA's certificate is written for the client to trust", EXPLICIT_NEXT));
    };
    let authority = Authority::export(p.val("ca-name"), ca_out)
        .map_err(|e| fail(format!("the test CA could not be prepared: {e}"), EXPLICIT_NEXT))?;
    let upstream = upstream_config(p.val("upstream-ca").map(Path::new)).map_err(|e| fail(e, "name the PEM of the fixture server's CA with --upstream-ca"))?;
    let policy = HostPolicy { approved: hosts.split(',').filter(|h| !h.is_empty()).map(String::from).collect(), refuse_unapproved: client_ip.is_some() };
    let setup = Arc::new(Setup { client_ip, policy, authority, upstream, sink, seen: Mutex::default(), options: Options { readable_bodies: true, ..Options::default() }, exchanges: AtomicU32::new(0), connections: AtomicU32::new(0) });
    let forward = Forward::listen(listen, setup.clone(), stop).map_err(|e| fail(format!("the proxy did not listen on {listen}: {e}"), EXPLICIT_NEXT))?;
    Ok(Listening::Explicit(forward, setup))
}

struct RecordingPaths {
    run: Option<tempfile::TempDir>,
    set: PathBuf,
    trace: Option<PathBuf>,
    ca: Option<PathBuf>,
}

impl RecordingPaths {
    fn new(p: &Parsed) -> Result<Self, Fail> {
        let Some(root) = p.val("run-root") else {
            let set = p.val("set").ok_or_else(|| fail("--set <dir> or --run-root <dir> is required", NEXT))?;
            return Ok(Self { run: None, set: set.into(), trace: p.val("trace").map(Into::into), ca: p.val("ca-out").map(Into::into) });
        };
        let help = "wf mimic proxy record --help";
        if ["set", "trace", "ca-out", "device"].iter().any(|name| p.val(name).is_some()) {
            return Err(fail("--run-root provides its own set, trace and CA paths and does not change device settings", help));
        }
        let root = Path::new(root).canonicalize().map_err(|e| fail(e.to_string(), help))?;
        let metadata = root.metadata().map_err(|e| fail(e.to_string(), help))?;
        if !metadata.is_dir() || metadata.permissions().mode() & 0o077 != 0 {
            return Err(fail("--run-root requires a private directory with mode 0700", help));
        }
        let run = tempfile::Builder::new().prefix("capture-").permissions(std::fs::Permissions::from_mode(0o700))
            .tempdir_in(root).map_err(|e| fail(e.to_string(), help))?;
        let (set, trace, ca) = (run.path().join("cassette"), run.path().join("trace.jsonl"), run.path().join("ca.pem"));
        Ok(Self { run: Some(run), set, trace: Some(trace), ca: Some(ca) })
    }

    fn mark_started(&mut self, ready: Option<&str>, mut note: serde_json::Value) -> Result<(), Fail> {
        if let Some(trace) = &self.trace {
            note["trace"] = json!(trace);
        }
        if let Some(ready) = ready {
            let target = Path::new(ready);
            let parent = target.parent().filter(|path| !path.as_os_str().is_empty()).unwrap_or_else(|| Path::new("."));
            let publish = || -> std::io::Result<()> {
                let mut pending = tempfile::NamedTempFile::new_in(parent)?;
                writeln!(pending, "{note}")?;
                pending.persist(target)?;
                Ok(())
            };
            publish().map_err(|e| fail(format!("{ready}: {e}"), "name a writable --ready file"))?;
        }
        if let Some(run) = self.run.take() {
            let _ = run.keep();
        }
        Ok(())
    }
}

pub fn record_verb(p: &Parsed) -> Done {
    DeviceSession::validate(p)?;
    let source = p.val("upstream-source").map(|value| {
        value.parse::<IpAddr>().ok().filter(IpAddr::is_loopback)
            .ok_or_else(|| fail("--upstream-source requires a loopback IP address", NEXT))
    }).transpose()?;
    if source.is_some() && (p.val("upstream").is_none() || p.val("allow-host").is_some()) {
        return Err(fail("--upstream-source requires --upstream", NEXT));
    }
    let mut paths = RecordingPaths::new(p)?;
    let set = set_ref(paths.set.to_str().ok_or_else(|| fail("the set path must use UTF-8", NEXT))?);
    if set.dir.join("cassette.json").exists() {
        return Err(fail(format!("{} holds a recording of its own", set.dir.display()), "name another --set directory: a recording is never written over"));
    }
    let (listen, client_ip) = capture_listen(p)?;
    let number = |name: &str| p.val(name).map(|v| v.parse::<u64>().map_err(|_| fail(format!("--{name} is not a number"), "wf mimic proxy record --help"))).transpose();
    let (duration, max_events) = (number("duration")?.filter(|d| *d > 0), number("max-events")?.unwrap_or(0));
    let rules = rules_of(p, &set.dir)?;
    let policy = policy_for(&rules, Policy { declared: declared(p)?, masks: masks(p)?, ..Policy::default() });
    let meta = meta(p, &set.dir)?;
    let stop = Arc::new(AtomicBool::new(false));
    for signal in [signal_hook::consts::SIGINT, signal_hook::consts::SIGTERM] {
        let _ = signal_hook::flag::register(signal, stop.clone());
    }
    let trace = match &paths.trace {
        None => None,
        Some(path) => {
            let file = OpenOptions::new().write(true).create_new(true).mode(0o600).open(path).map_err(|e| fail(format!("{}: {e}", path.display()), "name a --trace file that does not exist yet"))?;
            Some(Arc::new(Mutex::new(Recorder::new(file, 0, stop.clone()))))
        }
    };
    let events: Arc<Mutex<Vec<(Event, u64)>>> = Arc::default();
    let started = Instant::now();
    let sink: Sink = {
        let (events, trace, stop) = (events.clone(), trace.clone(), stop.clone());
        Arc::new(move |event: Event| {
            if let Some(trace) = &trace {
                trace.lock().unwrap_or_else(|e| e.into_inner()).record(event.clone());
            }
            let mut events = events.lock().unwrap_or_else(|e| e.into_inner());
            events.push((event, started.elapsed().as_millis() as u64));
            if max_events > 0 && events.len() as u64 >= max_events {
                stop.store(true, Ordering::SeqCst);
            }
        })
    };
    let proxy = match (p.val("upstream"), p.val("allow-host")) {
        (Some(upstream), None) => {
            let upstream = upstream_addr(upstream)?;
            if source.is_some_and(|ip| ip.is_ipv4() != upstream.is_ipv4()) {
                return Err(fail("--upstream-source and --upstream must use the same address family", NEXT));
            }
            let options = Options { readable_bodies: true, upstream_source: source };
            let proxy = Proxy::listen_with(listen, upstream, sink, stop.clone(), options).map_err(|e| fail(format!("the proxy did not listen on {listen}: {e}"), NEXT))?;
            Listening::Reverse(proxy, upstream_public(upstream))
        }
        (None, Some(hosts)) => explicit(p, hosts, paths.ca.as_deref(), listen, client_ip, sink, stop.clone())?,
        _ => return Err(fail("name the server with --upstream <url>, or the hosts an explicit proxy may read with --allow-host <host,...>: one of the two", NEXT)),
    };
    let (bound, public) = (proxy.addr(), proxy.public());
    if let Some(trace) = &trace {
        trace.lock().unwrap_or_else(|e| e.into_inner()).header(&public, bound);
    }
    let mut session = match &proxy {
        Listening::Explicit(_, setup) => DeviceSession::start(p, bound, &setup.authority)?,
        Listening::Reverse(..) => None,
    };
    let enrollment = match &proxy {
        Listening::Explicit(_, setup) => Some(setup.authority.enrollment(bound)),
        Listening::Reverse(..) => None,
    };
    let mut note = json!({"listen": bound.to_string(), "upstream": public, "set": set.dir.display().to_string()});
    if let Some(enrollment) = &enrollment {
        note["enrollment"] = enrollment.clone();
    }
    if let Some(session) = &session {
        note["device_session"] = session.evidence();
    }
    paths.mark_started(p.val("ready"), note)?;
    eprintln!("mimic proxy record: listening on {bound}, forwarding to {public}, recording into {}", set.dir.display());
    if let Some(enrollment) = &enrollment {
        eprintln!("mimic proxy record: enrollment {enrollment}");
    }
    serve_until(&stop, duration, || false, || proxy.live());
    let gaps = match &proxy {
        Listening::Explicit(_, setup) => json!(gaps(&setup.policy, &setup.seen.lock().unwrap_or_else(|e| e.into_inner()))),
        Listening::Reverse(..) => json!({}),
    };
    if let Some(session) = &mut session {
        session.finish()?;
    }
    drop(proxy);
    if let Some(trace) = &trace {
        trace.lock().unwrap_or_else(|e| e.into_inner()).footer();
    }
    let events = std::mem::take(&mut *events.lock().unwrap_or_else(|e| e.into_inner()));
    let (events, elapsed_ms): (Vec<_>, Vec<_>) = events.into_iter().unzip();
    let recorded = match record_with_timing(&events, &elapsed_ms, rules, &policy, meta) {
        Ok(recorded) => recorded,
        Err(leak) => {
            let out = json!({
                "ok": false, "set": set.name, "wrote": [], "warnings": [],
                "error": format!("nothing was written: {leak}"),
                "next": "name the credential's key in a secret-key rule of the set's rules.json (or pass its value with --secret-env), then record again",
            });
            return Ok((out, 1));
        }
    };
    let mut store = FsStore::new(set.dir.parent().unwrap_or(Path::new(".")));
    store.write(&set.name, &recorded.set).map_err(|e| fail(e.to_string(), "make the set directory writable"))?;
    let mut wrote: Vec<String> = set.store.files_of(&set.name).iter().map(|f| f.display().to_string()).collect();
    wrote.push(set.dir.join(RULES_FILE).display().to_string());
    let toml = set.dir.join("mimic.toml");
    if !toml.exists() {
        let text = if p.val("preset") == Some("t3") { format!("{SET_TOML}{T3_REPLAY_TOML}") } else { SET_TOML.to_string() };
        std::fs::write(&toml, text).map_err(|e| fail(format!("{}: {e}", toml.display()), "make the set directory writable"))?;
        wrote.push(toml.display().to_string());
    }
    wrote.extend(paths.trace.map(|path| path.display().to_string()));
    let cassette = &recorded.set.cassette;
    let count = |op: &str| cassette.interactions.iter().filter(|i| i.op.as_deref() == Some(op)).count();
    let ok = recorded.failures.is_empty();
    let mut out = json!({
        "ok": ok, "set": set.name, "kind": cassette.header.provenance.kind, "upstream": public, "listen": bound.to_string(),
        "interactions": cassette.interactions.len(), "http": count("http"), "ws": count("ws"), "upstream_connections": conn::dials(),
        "fixtures": recorded.sanitised.fixtures, "failures": recorded.failures, "gaps": gaps, "wrote": wrote, "warnings": [],
        "next": format!("wf mimic proxy replay {}", set.dir.display()),
    });
    if let Some(enrollment) = enrollment {
        out["enrollment"] = enrollment;
    }
    if let Some(session) = session {
        out["device_session"] = session.evidence();
        out["device_session"]["restored"] = json!(true);
    }
    Ok((out, i32::from(!ok)))
}
