use agent_api_client::Config;
use axum::http::HeaderValue;
use serde_json::json;
use serve_lifecycle::traffic::{self, asynchronous::ObservedListener};
use std::{net::SocketAddr, path::PathBuf};
use conductor_serve::serve::{self, Settings};
use wf_kit::args::{parse_spec, Positional, Spec};

const USAGE: &str = "wf conductor-serve serve --native <loopback:port> --rca <loopback:port> --project <id> --repository <workspace> --state <file> [--listen <loopback:port>] [--traffic-dir <dir>]";
const INVENTORY: &str = "wf conductor-serve inspect-cassette --interactions <interactions.jsonl> [--baseline <inventory.json>] [--find-cmds <commands.txt>]";
const STATUS: &str = include_str!("../infrastructure/status.txt");
const STOP: &str = include_str!("../infrastructure/stop.txt");
const CASSETTE: Spec = Spec {
    values: &["interactions", "baseline", "find-cmds", "stock-symbols"],
    positional: Positional::None,
    ..Spec::NONE
};
const CHECK_SCHEMA: &str = "wf conductor-serve check-schema --database <fixture-conductor.db> [--inventory]";
const SCHEMA: Spec = Spec {
    values: &["database"],
    flags: &["inventory"],
    positional: Positional::None,
    ..Spec::NONE
};
const SERVE: Spec = Spec {
    values: &["native", "rca", "project", "repository", "state", "listen", "traffic-dir"],
    positional: Positional::None,
    ..Spec::NONE
};

fn main() -> std::process::ExitCode {
    let runtime = tokio::runtime::Runtime::new().expect("the async runtime starts");
    wf_kit::cli::traced("conductor-serve", || runtime.block_on(run()))
}

async fn run() -> std::process::ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args = if args.first().is_some_and(|s| s == "conductor-serve") {
        &args[1..]
    } else {
        &args
    };
    if args
        .first()
        .is_some_and(|s| matches!(s.as_str(), "help" | "--help" | "-h"))
    {
        println!("{USAGE}\n{CHECK_SCHEMA}\n{INVENTORY}\nwf conductor-serve status [--pid <pid>]\nwf conductor-serve stop [--pid <pid>]\nSet CONDUCTOR_RCA_BEARER for RCA. CONDUCTOR_NATIVE_BEARER optionally supplies the native fixture authorization.");
        return std::process::ExitCode::SUCCESS;
    }
    wf_kit::help::register(
        &[&[
            ("conductor-serve serve", false, USAGE),
            ("conductor-serve inspect-cassette", false, INVENTORY),
            ("conductor-serve check-schema", false, CHECK_SCHEMA),
        ]],
        wf_kit::help::Hooks::NONE,
    );
    if let Some((verb, rest)) = args.split_first().filter(|(verb, _)| matches!(verb.as_str(), "status" | "stop")) {
        if matches!(rest, [flag] if matches!(flag.as_str(), "help" | "--help" | "-h")) {
            print!("{}", if verb == "status" { STATUS } else { STOP });
            return std::process::ExitCode::SUCCESS;
        }
        return std::process::ExitCode::from(serve_lifecycle::LocalService::CONDUCTOR.control(verb, rest).unwrap_or(2) as u8);
    }
    let (result, usage) = match args.first().map(String::as_str) {
        Some("inspect-cassette") => (inspect(&args[1..]), INVENTORY),
        Some("check-schema") => (check(&args[1..]), CHECK_SCHEMA),
        _ => (start(args).await, USAGE),
    };
    match result {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            println!("{}", json!({"ok":false,"error":error,"next":usage}));
            std::process::ExitCode::FAILURE
        }
    }
}

fn inspect(args: &[String]) -> Result<(), String> {
    if matches!(args, [flag] if matches!(flag.as_str(), "help" | "--help" | "-h")) {
        println!("{INVENTORY}");
        return Ok(());
    }
    let parsed = parse_spec(args, &CASSETTE).ok_or("Invalid inspect-cassette arguments")?;
    let path = parsed.val("interactions").filter(|s| !s.is_empty()).ok_or("Missing --interactions")?;
    let baseline = parsed.val("baseline").map(std::path::Path::new);
    let stock_symbols = parsed.val("find-cmds").or_else(|| parsed.val("stock-symbols")).map(std::path::Path::new);
    println!("{}", conductor_serve::infrastructure::cassette::inventory(
        std::path::Path::new(path), baseline, stock_symbols,
    )?);
    Ok(())
}

fn check(args: &[String]) -> Result<(), String> {
    if matches!(args, [flag] if matches!(flag.as_str(), "help" | "--help" | "-h")) {
        println!("{CHECK_SCHEMA}");
        return Ok(());
    }
    let parsed = parse_spec(args, &SCHEMA).ok_or("Invalid check-schema arguments")?;
    let path = parsed.val("database").filter(|s| !s.is_empty()).ok_or("Missing --database")?;
    let result = conductor_serve::infrastructure::schema::check(
        std::path::Path::new(path), parsed.flag("inventory"),
    )?;
    println!("{result}");
    Ok(())
}

async fn start(args: &[String]) -> Result<(), String> {
    let args = args
        .strip_prefix(&["serve".to_string()])
        .ok_or("Expected serve")?;
    let parsed = parse_spec(args, &SERVE).ok_or("Invalid conductor-serve arguments")?;
    let required = |name: &'static str| {
        parsed
            .val(name)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| format!("Missing --{name}"))
    };
    let native = address(required("native")?, false)?;
    let rca = address(required("rca")?, false)?;
    let bearer = std::env::var("CONDUCTOR_RCA_BEARER")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .ok_or("Missing CONDUCTOR_RCA_BEARER")?;
    let native_bearer = std::env::var("CONDUCTOR_NATIVE_BEARER")
        .ok()
        .map(|token| {
            HeaderValue::from_str(&format!("Bearer {token}"))
                .map_err(|_| "Invalid CONDUCTOR_NATIVE_BEARER")
        })
        .transpose()?;
    let settings = Settings {
        native,
        native_bearer,
        rca: Config::new(format!("ws://{rca}"), bearer),
        database: PathBuf::from(required("state")?),
        project: required("project")?.into(),
        repository: required("repository")?.into(),
    };
    let router = serve::router(settings)?;
    let listener = tokio::net::TcpListener::bind(address(
        parsed.val("listen").unwrap_or("127.0.0.1:0"),
        true,
    )?)
    .await
    .map_err(|e| e.to_string())?;
    let listen = listener.local_addr().map_err(|e| e.to_string())?;
    let mut terminate = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        .map_err(|e| e.to_string())?;
    let mut interrupt = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::interrupt())
        .map_err(|e| e.to_string())?;
    let tap = traffic::open(parsed.val("traffic-dir").map(std::path::Path::new), "conductor-traffic/1").map_err(|e| e.to_string())?;
    let mut receipt = json!({"ok":true,"listen":listen.to_string()});
    if let Some(tap) = &tap {
        receipt["trafficSocket"] = json!(tap.socket);
    }
    println!("{receipt}");
    let observed = ObservedListener::new(listener, tap.as_ref().map(|tap| tap.traffic.clone()));
    axum::serve(observed, router)
        .with_graceful_shutdown(async move {
            tokio::select! {
                _ = terminate.recv() => {},
                _ = interrupt.recv() => {},
            }
        })
        .await
        .map_err(|e| e.to_string())
}

fn address(input: &str, allow_zero: bool) -> Result<SocketAddr, String> {
    let addr: SocketAddr = input
        .parse()
        .map_err(|_| "Expected a numeric loopback address and port")?;
    if addr.ip().is_loopback() && (allow_zero || addr.port() != 0) {
        Ok(addr)
    } else {
        Err("Expected a loopback address with a usable port".into())
    }
}
