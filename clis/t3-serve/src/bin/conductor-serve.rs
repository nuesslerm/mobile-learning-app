use agent_api_client::Config;
use axum::http::HeaderValue;
use serde_json::json;
use std::{net::SocketAddr, path::PathBuf};
use t3_serve::conductor::serve::{self, Settings};
use wf_kit::args::{parse_spec, Positional, Spec};

const USAGE: &str = "wf conductor-serve serve --native <loopback:port> --rca <loopback:port> --project <id> --repository <workspace> --state <file> [--listen <loopback:port>]";
const SERVE: Spec = Spec {
    values: &["native", "rca", "project", "repository", "state", "listen"],
    positional: Positional::None,
    ..Spec::NONE
};

#[tokio::main]
async fn main() -> std::process::ExitCode {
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
        println!("{USAGE}\nSet CONDUCTOR_RCA_BEARER for RCA. CONDUCTOR_NATIVE_BEARER optionally supplies the native fixture authorization.");
        return std::process::ExitCode::SUCCESS;
    }
    wf_kit::help::register(
        &[&[("conductor-serve serve", false, USAGE)]],
        wf_kit::help::Hooks::NONE,
    );
    match start(args).await {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            println!("{}", json!({"ok":false,"error":error,"next":USAGE}));
            std::process::ExitCode::FAILURE
        }
    }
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
    t3_serve::conductor::adapters::state::Store::open(&settings.database)?;
    let listener = tokio::net::TcpListener::bind(address(
        parsed.val("listen").unwrap_or("127.0.0.1:0"),
        true,
    )?)
    .await
    .map_err(|e| e.to_string())?;
    let listen = listener.local_addr().map_err(|e| e.to_string())?;
    println!("{}", json!({"ok":true,"listen":listen.to_string()}));
    serve::run(listener, settings)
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
