use crate::infrastructure::child_env::command;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::net::{IpAddr, SocketAddr};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const TRACE_TAIL: u64 = 256 * 1024;

pub(super) struct Job<'a> {
    pub(super) pid: u32,
    parent: u32,
    pub(super) uid: u32,
    tty: &'a str,
    process_state: &'a str,
    pub(super) started: &'a str,
    pub(super) kind: &'a str,
    args: &'a str,
}

impl<'a> Job<'a> {
    pub(super) fn parse(line: &'a str) -> Option<Self> {
        let (pid, rest) = word(line)?;
        let (parent, rest) = word(rest)?;
        let (uid, rest) = word(rest)?;
        let (tty, rest) = word(rest)?;
        let (process_state, started) = word(rest)?;
        if process_state.contains('Z') {
            return None;
        }
        let mut rest = started;
        for _ in 0..5 {
            (_, rest) = word(rest)?;
        }
        let started = started[..started.len() - rest.len()].trim_end();
        let (name, command) = word(rest)?;
        if !matches!(name, "wf" | "wf-mimic") {
            return None;
        }
        let (program, args) = command.split_once(" mimic ")?;
        if !matches!(Path::new(program).file_name()?.to_str()?, "wf" | "wf-mimic") {
            return None;
        }
        let mut words = args.split_whitespace();
        let kind = match (words.next()?, words.next()) {
            ("proxy", Some("gateway")) => "proxy gateway",
            ("proxy", Some("record")) => "proxy record",
            ("proxy", Some("replay")) => "proxy replay",
            ("proxy", Some("check")) => "proxy check",
            ("proxy", Some(option)) if option.starts_with("--") => "proxy observer",
            (kind @ ("record" | "replay" | "capture" | "record-projects" | "exec"), _) => kind,
            ("conductor", Some("run")) | ("electron", Some(_)) => "electron fixture",
            _ => return None,
        };
        Some(Self {
            pid: pid.parse().ok()?,
            parent: parent.parse().ok()?,
            uid: uid.parse().ok()?,
            tty,
            process_state,
            started,
            kind,
            args,
        })
    }

    fn option(&self, name: &str) -> Option<&'a str> {
        let flag = format!(" --{name}");
        let values = self.args.match_indices(&flag).filter_map(|(index, _)| {
            let suffix = &self.args[index + flag.len()..];
            suffix
                .strip_prefix(' ')
                .or_else(|| suffix.strip_prefix('='))
        });
        let value = values.last()?;
        let value = value.split(" --").next()?.trim();
        (!value.is_empty()).then_some(value)
    }

    fn report(&self, tcp: Option<&Tcp>, service: Option<&String>, now: u64) -> Value {
        let cwd = std::cell::OnceCell::new();
        let mut job_path = |value: &str| {
            let path = PathBuf::from(value);
            if path.is_absolute() {
                Some(path)
            } else {
                cwd.get_or_init(|| process_cwd(self.pid))
                    .as_ref()
                    .map(|directory| directory.join(path))
            }
        };
        let ready = self
            .option("ready")
            .and_then(&mut job_path)
            .and_then(read_json);
        let mode = (self.kind == "proxy gateway").then(|| {
            self.option("mode-file")
                .map_or("record".to_owned(), |path| {
                    job_path(path)
                        .as_deref()
                        .map_or_else(|| "unavailable".to_owned(), mode_in)
                })
        });
        let owner = if service.is_some() {
            "launchd"
        } else if self.parent == 1 || matches!(self.tty, "?" | "??" | "-") {
            "detached"
        } else if self.process_state.contains('+') {
            "foreground"
        } else {
            "background"
        };
        let empty = Tcp::default();
        let sockets = tcp.unwrap_or(&empty);
        let configured_listen = socket(self.option("listen")).filter(|addr| addr.port() != 0);
        let ready_listen = socket(ready.as_ref().and_then(|row| row["listen"].as_str()));
        let listen = sockets.listeners.first().cloned().or_else(|| {
            ready_listen
                .or(configured_listen)
                .map(|addr| addr.to_string())
        });
        let trace = self
            .option("trace")
            .or_else(|| {
                (self.kind == "proxy observer")
                    .then(|| self.option("out"))
                    .flatten()
            })
            .or_else(|| ready.as_ref()?.get("trace")?.as_str())
            .and_then(&mut job_path);
        let set = self
            .option("set")
            .or_else(|| ready.as_ref()?.get("set")?.as_str())
            .or_else(|| {
                let positional = self.args.strip_prefix("proxy replay ")?;
                (!positional.starts_with('-'))
                    .then(|| positional.split(" --").next().unwrap_or(positional))
            })
            .and_then(&mut job_path);
        let approved: Vec<_> = self
            .option("allow-host")
            .unwrap_or_default()
            .split(',')
            .map(str::trim)
            .filter(|host| {
                !host.is_empty()
                    && host.bytes().all(|c| {
                        c.is_ascii_alphanumeric() || matches!(c, b'.' | b'-' | b':' | b'[' | b']')
                    })
            })
            .collect();
        json!({
            "pid": self.pid, "parentPid": self.parent, "job": self.kind, "owner": owner, "service": service,
            "state": match tcp {
                Some(_) if sockets.established > 0 => "connected",
                Some(_) if !sockets.listeners.is_empty() => "listening",
                _ => "running",
            },
            "listen": listen, "mode": mode, "approvedHosts": approved,
            "clientIp": self.option("client-ip").and_then(|ip| ip.parse::<IpAddr>().ok()),
            "recorder": socket(self.option("recorder")), "replay": socket(self.option("replay")),
            "set": set,
            "upstream": self.option("upstream").and_then(upstream_origin),
            "tcp": tcp.map(|t| json!({"listeners": t.listeners, "established": t.established})),
            "trace": trace.as_deref().map(|path| trace_activity(path, now)),
        })
    }
}

fn word(text: &str) -> Option<(&str, &str)> {
    text.trim_start()
        .split_once(char::is_whitespace)
        .map(|(word, rest)| (word, rest.trim_start()))
}

fn socket(value: Option<&str>) -> Option<SocketAddr> {
    value?.parse().ok()
}

fn upstream_origin(value: &str) -> Option<String> {
    let (scheme, tail) = value.split_once("://")?;
    let authority = tail.split(['/', '?', '#']).next()?;
    let (host, port) = authority.rsplit_once(':').unwrap_or((
        authority,
        if matches!(scheme, "https" | "wss") {
            "443"
        } else {
            "80"
        },
    ));
    let port: u16 = port.parse().ok()?;
    if !matches!(scheme, "http" | "https" | "ws" | "wss")
        || !(host == "localhost" || host.trim_matches(['[', ']']).parse::<IpAddr>().is_ok())
    {
        return None;
    }
    Some(format!("{scheme}://{host}:{port}"))
}

fn process_cwd(pid: u32) -> Option<PathBuf> {
    if cfg!(target_os = "linux") {
        return fs::read_link(format!("/proc/{pid}/cwd")).ok();
    }
    let output = waits::output(command("lsof")
        .args(["-a", "-p", &pid.to_string(), "-d", "cwd", "-Fn"]), waits::TOOL_DEADLINE)
        .ok()?;
    let line = std::str::from_utf8(&output.stdout)
        .ok()?
        .lines()
        .find_map(|line| line.strip_prefix("n/"))?;
    Some(Path::new("/").join(line))
}

fn open_regular(path: &Path) -> Option<File> {
    if !path.metadata().ok()?.is_file() {
        return None;
    }
    File::open(path).ok()
}

fn read_json(path: impl AsRef<Path>) -> Option<Value> {
    serde_json::from_reader(open_regular(path.as_ref())?.take(64 * 1024)).ok()
}

fn mode_in(path: &Path) -> String {
    let mut value = String::new();
    if let Some(file) = open_regular(path) {
        if file.take(128).read_to_string(&mut value).is_err() {
            return "unavailable".to_owned();
        }
    }
    match value.trim() {
        mode @ ("record" | "replay" | "pass-through") => mode.to_owned(),
        _ => "unavailable".to_owned(),
    }
}

#[derive(Default)]
struct Tcp {
    listeners: BTreeSet<String>,
    established: u32,
}

fn sockets(jobs: &[Job<'_>]) -> Option<BTreeMap<u32, Tcp>> {
    if jobs.is_empty() {
        return Some(BTreeMap::new());
    }
    let ids = jobs
        .iter()
        .map(|job| job.pid.to_string())
        .collect::<Vec<_>>()
        .join(",");
    let result = waits::output(command("lsof")
        .args(["-nP", "-a", "-p", &ids, "-iTCP", "-FpnT"]), waits::TOOL_DEADLINE)
        .ok()?;
    if !result.status.success() && !(result.status.code() == Some(1) && result.stderr.is_empty()) {
        return None;
    }
    let mut found = BTreeMap::<u32, Tcp>::new();
    let (mut pid, mut address) = (None, "");
    for line in std::str::from_utf8(&result.stdout).ok()?.lines() {
        match line.as_bytes().first() {
            Some(b'p') => {
                pid = line[1..].parse().ok();
                address = "";
            }
            Some(b'n') => address = &line[1..],
            Some(b'T') => {
                let Some(pid) = pid else { continue };
                match line {
                    "TST=LISTEN" if !address.is_empty() => {
                        found
                            .entry(pid)
                            .or_default()
                            .listeners
                            .insert(address.to_owned());
                    }
                    "TST=ESTABLISHED" => found.entry(pid).or_default().established += 1,
                    _ => {}
                }
            }
            _ => {}
        }
    }
    Some(found)
}

pub(super) fn services() -> Result<BTreeMap<String, Option<u32>>, &'static str> {
    if !cfg!(target_os = "macos") {
        return Ok(BTreeMap::new());
    }
    let result = waits::output(command("/bin/launchctl")
        .arg("list"), waits::TOOL_DEADLINE)
        .map_err(|_| "Could not list Mimic launch agents")?;
    if !result.status.success() {
        return Err("launchctl failed while listing Mimic launch agents");
    }
    Ok(String::from_utf8_lossy(&result.stdout)
        .lines()
        .filter_map(|line| {
            let mut fields = line.split_whitespace();
            let pid = fields.next()?.parse().ok();
            fields.next()?;
            let label = fields.next()?;
            label
                .starts_with("build.wf.mimic.")
                .then(|| (label.to_owned(), pid))
        })
        .collect())
}

fn trace_activity(path: &Path, now: u64) -> Value {
    let details = (|| {
        let mut file = open_regular(path)?;
        let bytes = file.metadata().ok()?.len();
        let start = bytes.saturating_sub(TRACE_TAIL);
        file.seek(SeekFrom::Start(start)).ok()?;
        let reader = BufReader::new(file.take(TRACE_TAIL));
        let latest = reader
            .lines()
            .map_while(Result::ok)
            .skip(usize::from(start > 0))
            .filter_map(|line| serde_json::from_str::<Value>(&line).ok())
            .filter(|event| event["kind"] != "header")
            .filter_map(|event| event["at_ms"].as_u64())
            .max();
        Some((bytes, latest))
    })();
    let (bytes, latest) = details.unwrap_or_default();
    json!({"path": path, "readable": details.is_some(), "bytes": bytes, "tailOnly": bytes > TRACE_TAIL, "lastEventAtMs": latest,
           "lastEventAgeSeconds": latest.map(|value| now.saturating_sub(value) / 1000)})
}

fn state_dir() -> Option<PathBuf> {
    std::env::var_os("XDG_STATE_HOME")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/state")))
        .map(|path| path.join("wf-mimic"))
}

fn saved_gateways(root: &Path, jobs: &[Value], now: u64) -> Vec<Value> {
    let mut gateways = Vec::new();
    for dir in fs::read_dir(root).into_iter().flatten().flatten() {
        let path = dir.path();
        let ready = ["gateway-ready.json", "ready.json", "ready-gateway.json"]
            .iter()
            .filter_map(|name| read_json(path.join(name)))
            .find(|row| row["schema"] == "mimic-proxy-gateway/1");
        let Some(ready) = ready else { continue };
        let Some(address) = socket(ready["listen"].as_str()) else {
            continue;
        };
        let active = jobs
            .iter()
            .find(|job| job["job"] == "proxy gateway" && job["listen"] == address.to_string());
        let recorder = socket(ready["recorder"].as_str());
        let recorder_job = recorder.and_then(|address| {
            jobs.iter()
                .find(|job| job["job"] == "proxy record" && job["listen"] == address.to_string())
        });
        let saved_trace = ["recorder-ready.json", "recording-ready.json"]
            .iter()
            .filter_map(|name| read_json(path.join(name)))
            .find(|row| socket(row["listen"].as_str()) == recorder);
        let trace = recorder_job
            .and_then(|job| job.get("trace"))
            .filter(|v| !v.is_null())
            .cloned()
            .or_else(|| {
                Some(trace_activity(
                    Path::new(saved_trace.as_ref()?.get("trace")?.as_str()?),
                    now,
                ))
            });
        gateways.push(json!({
            "directory": path, "listen": address, "recorder": recorder,
            "recorderState": recorder_job.and_then(|job| job["state"].as_str()).unwrap_or("stopped"),
            "trace": trace,
            "mode": active.and_then(|job| job["mode"].as_str()).map(str::to_owned).unwrap_or_else(|| mode_in(&path.join("mode"))),
            "state": active.and_then(|job| job["state"].as_str()).unwrap_or("stopped"),
        }));
    }
    gateways.sort_by(|a, b| a["directory"].as_str().cmp(&b["directory"].as_str()));
    gateways
}

fn mac_proxy() -> Option<Value> {
    if !cfg!(target_os = "macos") {
        return None;
    }
    let result = waits::output(command("scutil").arg("--proxy"), waits::TOOL_DEADLINE).ok()?;
    if !result.status.success() {
        return None;
    }
    let output = std::str::from_utf8(&result.stdout).ok()?;
    let fields: BTreeMap<_, _> = output
        .lines()
        .filter_map(|line| {
            let (key, value) = line.trim().split_once(" : ")?;
            Some((key, value))
        })
        .collect();
    let enabled = |key| fields.get(key) == Some(&"1");
    Some(json!({
        "http": enabled("HTTPEnable"), "https": enabled("HTTPSEnable"),
        "socks": enabled("SOCKSEnable"), "automaticConfig": enabled("ProxyAutoConfigEnable"),
        "automaticDiscovery": enabled("ProxyAutoDiscoveryEnable")
    }))
}

pub(super) fn processes() -> Result<String, &'static str> {
    let result = waits::output(command("/bin/ps")
        .args([
            "-axww",
            "-o",
            "pid=,ppid=,uid=,tty=,stat=,lstart=,ucomm=,command=",
        ])
        .env("LC_ALL", "C"), waits::TOOL_DEADLINE)
        .map_err(|_| "Could not read the OS process table with ps")?;
    if !result.status.success() {
        return Err("ps failed while reading the OS process table");
    }
    Ok(String::from_utf8_lossy(&result.stdout).into_owned())
}

pub(crate) fn report(root: Option<&str>) -> Result<Value, &'static str> {
    let processes = processes()?;
    let mut jobs: Vec<_> = processes.lines().filter_map(Job::parse).collect();
    jobs.sort_by_key(|job| job.pid);
    let tcp = sockets(&jobs);
    let services = services().unwrap_or_default();
    let services: BTreeMap<_, _> = services
        .into_iter()
        .filter_map(|(label, pid)| Some((pid?, label)))
        .collect();
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64;
    let empty = Tcp::default();
    let jobs: Vec<_> = jobs
        .iter()
        .map(|job| {
            let conn = tcp
                .as_ref()
                .map(|table| table.get(&job.pid).unwrap_or(&empty));
            job.report(conn, services.get(&job.pid), now)
        })
        .collect();
    let mac = mac_proxy();
    let mut warnings = Vec::new();
    if tcp.is_none() {
        warnings.push("TCP socket inspection unavailable; install lsof or check OS permissions.");
    }
    if cfg!(target_os = "macos") && mac.is_none() {
        warnings.push("Could not read effective macOS proxy settings.");
    }
    let root = root.map(PathBuf::from).or_else(state_dir);
    let saved = root
        .as_deref()
        .map(|path| saved_gateways(path, &jobs, now))
        .unwrap_or_default();
    Ok(json!({
        "ok": true, "checkedAtMs": now, "jobs": jobs,
        "savedGateways": saved, "macSystemProxy": mac, "warnings": warnings, "next": "wf mimic status --help",
    }))
}
