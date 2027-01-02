use serde_json::{json, Map, Value};
use serve_lifecycle::LocalService;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;
use wf_kit::args::{parse_spec, Positional, Spec};

const TARGETS: [(&str, LocalService); 5] = [
    ("service", LocalService::RCA_SERVICE),
    ("exec", LocalService::RCA_EXEC),
    ("t3", LocalService::T3),
    ("orca", LocalService::ORCA),
    ("conductor", LocalService::CONDUCTOR),
];
const SELECT: Spec = Spec {
    values: &["serve", "pid"],
    flags: &["service", "exec"],
    positional: Positional::None,
    ..Spec::NONE
};

pub fn run(action: &str, args: &[String]) -> Option<i32> {
    if action == "traffic" {
        return traffic(args);
    }
    if action == "pair" && (args == ["--reader"] || args == ["--reader", "--show"]) {
        return Some(crate::infrastructure::bearers::reader_invite(args.len() == 2));
    }
    if action == "pair" && args == ["--service"] {
        return Some(crate::infrastructure::bearers::invite());
    }
    if matches!(action, "start" | "pair") {
        return Some(launch(action, args));
    }
    let parsed = parse_spec(args, &SELECT)?;
    let targets = parsed.values("serve");
    let count =
        targets.len() + usize::from(parsed.flag("exec")) + usize::from(parsed.flag("service"));
    if count > 1 {
        return Some(usage(
            action,
            "Choose exactly one of --exec, --service, or --serve.",
        ));
    }
    let selected = match targets.as_slice() {
        [name @ ("t3" | "orca" | "conductor")] => Some(*name),
        [_] => return Some(usage(action, "--serve needs t3, orca, or conductor.")),
        _ if parsed.flag("service") => Some("service"),
        _ if parsed.flag("exec") => Some("exec"),
        _ => None,
    };
    let pid = match parsed.values("pid").as_slice() {
        [] => None,
        [raw] => match raw.parse::<i32>().ok().filter(|pid| *pid > 0) {
            Some(pid) => Some(pid),
            None => return Some(usage(action, "--pid needs a positive process ID.")),
        },
        _ => return Some(usage(action, "Supply --pid once.")),
    };
    if let Some((name, service)) = TARGETS.iter().find(|(name, _)| Some(*name) == selected) {
        let selector = match *name {
            "exec" | "service" => format!("--{name}"),
            _ => format!("--serve {name}"),
        };
        return Some(service.control_for(action, pid, &format!("wf rca status {selector}")));
    }
    if action == "stop" || pid.is_some() {
        return Some(usage(
            action,
            "Select a target with --service, --exec, or --serve t3|orca|conductor.",
        ));
    }
    Some(status_all())
}

fn traffic(args: &[String]) -> Option<i32> {
    use std::io::{self, BufRead, Write};
    use std::os::unix::net::UnixStream;
    use std::path::Path;

    let spec = Spec {
        values: &["serve", "traffic-dir"],
        flags: &["exec", "service"],
        required: &["traffic-dir"],
        positional: Positional::None,
        ..Spec::NONE
    };
    let parsed = parse_spec(args, &spec)?;
    let selector_flags: Vec<_> = parsed.flags.iter().filter(|flag| *flag != "json").collect();
    let schema = match (parsed.values("serve").as_slice(), selector_flags.as_slice()) {
        (["t3"], []) => "t3-traffic/1",
        (["orca"], []) => "orca-traffic/1",
        (["conductor"], []) => "conductor-traffic/1",
        ([], [flag]) if *flag == "exec" => "exec-traffic/1",
        ([], [flag]) if *flag == "service" => "rca-service-traffic/1",
        _ => return Some(usage("traffic", "Supply exactly one of --serve t3|orca|conductor, --exec, or --service.")),
    };
    if parsed.values("traffic-dir").len() != 1 {
        return Some(usage("traffic", "Supply one --traffic-dir."));
    }
    let socket = Path::new(parsed.val("traffic-dir")?).join("traffic.sock");
    let follow = || -> io::Result<()> {
        let mut reader = io::BufReader::new(tracing::info_span!("socket.connect", network.peer.address = %socket.display()).in_scope(|| UnixStream::connect(&socket))?);
        let mut output = io::stdout().lock();
        let mut line = Vec::new();
        reader.read_until(b'\n', &mut line)?;
        let ready: Value = serde_json::from_slice(&line)?;
        if ready["event"] != "ready" || ready["schema"] != schema || line.last() != Some(&b'\n') {
            return Err(io::Error::other(format!("Expected a {schema} traffic monitor")));
        }
        output.write_all(&line)?;
        output.flush()?;
        loop {
            line.clear();
            if reader.read_until(b'\n', &mut line)? == 0 {
                return Ok(());
            }
            if line.last() != Some(&b'\n') {
                return Err(io::Error::other(
                    "Traffic stream ended in the middle of a record",
                ));
            }
            output.write_all(&line)?;
            output.flush()?;
        }
    };
    Some(match follow() {
        Ok(()) => 0,
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => 0,
        Err(error) => {
            eprintln!("wf rca traffic: {}: {error}", socket.display());
            1
        }
    })
}

fn status_all() -> i32 {
    let targets: Map<String, Value> = TARGETS
        .iter()
        .map(|(name, service)| {
            let row = service
                .inspect(None)
                .unwrap_or_else(|error| json!({"ok": false, "error": error.to_string()}));
            (name.to_string(), row)
        })
        .collect();
    let ok = targets.values().all(|row| row["ok"] == true);
    println!(
        "{}",
        json!({"schema": "rca-local-status/1", "ok": ok, "targets": targets})
    );
    i32::from(!ok)
}

fn usage(action: &str, error: &str) -> i32 {
    println!(
        "{}",
        json!({"ok": false, "error": error, "next": format!("wf rca {action} --help")})
    );
    2
}

fn launch(action: &str, args: &[String]) -> i32 {
    let options = match args {
        [flag, rest @ ..] if flag == "--exec" => Some(("exec", rest)),
        [flag, name, rest @ ..] if flag == "--serve" => Some((name.as_str(), rest)),
        [flag, rest @ ..] => flag.strip_prefix("--serve=").map(|name| (name, rest)),
        [] => None,
    };
    let Some((target, rest)) = options else {
        return usage(action, "Start with --exec or --serve t3|orca|conductor.");
    };
    let (binary, noun, verb) = match (action, target) {
        ("start", "exec") => ("rca-exec", "exec", "serve"),
        ("start", "t3") => ("t3-serve", "t3", "serve"),
        ("start", "orca") => ("orca-serve", "orca-serve", "serve"),
        ("start", "conductor") => ("conductor-serve", "conductor-serve", "serve"),
        ("pair", "t3") => ("t3-serve", "t3", "pair"),
        ("pair", "orca") => ("orca-serve", "orca-serve", "pair"),
        ("pair", _) => {
            return usage(
                action,
                "Pairing is available with --service, --serve t3, or --serve orca.",
            )
        }
        _ => return usage(action, "Start with --exec or --serve t3|orca|conductor."),
    };
    let program = launcher().or_else(|| locate(binary));
    let error = match program {
        Some(program) => Command::new(program)
            .args([noun, verb])
            .args(rest)
            .env_remove("WF_RCA_LOCAL_LAUNCHER")
            .exec()
            .to_string(),
        None => format!("Could not find {binary} beside wf or on PATH."),
    };
    println!(
        "{}",
        json!({"ok": false, "error": error, "next": format!("Build {binary} or install it beside wf.")})
    );
    1
}

fn launcher() -> Option<PathBuf> {
    std::env::var_os("WF_RCA_LOCAL_LAUNCHER")
        .map(PathBuf::from)
        .or_else(|| {
            let current = std::env::current_exe().ok()?;
            (current.parent()?.file_name()? == "lazy"
                && current.file_name()?.to_str()?.starts_with("rca-"))
            .then(|| locate("wf"))
            .flatten()
        })
}

fn locate(binary: &str) -> Option<PathBuf> {
    let current = std::env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(PathBuf::from));
    let directories = std::env::var_os("PATH")
        .map(|path| std::env::split_paths(&path).collect::<Vec<_>>())
        .unwrap_or_default();
    current
        .into_iter()
        .chain(directories)
        .map(|dir| dir.join(binary))
        .find(|path| {
            path.metadata()
                .is_ok_and(|info| info.is_file() && info.permissions().mode() & 0o111 != 0)
        })
}
