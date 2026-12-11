
mod infrastructure;

use infrastructure::devices;
use infrastructure::http;
use infrastructure::rca;
use infrastructure::t3;
use infrastructure::devices::SqlDevices;
use rca_mobile_core::Failure;
use serde_json::json;
use serve_lifecycle::traffic::{self, asynchronous::ObservedListener};
use std::{env, path::PathBuf, sync::Arc};

#[tokio::main]
async fn main() {
    if let Err(error) = run().await {
        eprintln!(
            "{}",
            json!({"ok":false,"code":error.code,"error":error.message})
        );
        std::process::exit(1);
    }
}

async fn run() -> Result<(), Failure> {
    let mut args: Vec<_> = env::args().skip(1).collect();
    if args.first().is_some_and(|v| v == "rca-serve") {
        args.remove(0);
    }
    if args.is_empty()
        || args
            .iter()
            .any(|v| matches!(v.as_str(), "help" | "--help" | "-h"))
    {
        println!(
            "{}",
            json!({"usage":"wf rca-serve <serve|pair|serve-t3|pair-t3> [--state-dir DIR] [--traffic-dir DIR (serve or serve-t3)]","serve":"RCA_MOBILE_UPSTREAM, RCA_MOBILE_BEARER and optional RCA_MOBILE_BIND (default 127.0.0.1:3775)","pair":"Print a one-use pairing code, valid for five minutes","serve-t3":"T3 HTTP and orchestration WebSocket backed by RCA_MOBILE_UPSTREAM and RCA_MOBILE_BEARER. RCA_MOBILE_WORKSPACE selects the executor workspace. RCA_MOBILE_BIND defaults to 127.0.0.1:3775.","pair-t3":"Mint a T3 pairing link in the same state directory. RCA_MOBILE_PUBLIC_URL is the client-visible base URL."})
        );
        return Ok(());
    }
    let mut state_dir = None;
    let mut traffic_dir = None;
    let mut options = args[1..].chunks_exact(2);
    for option in &mut options {
        match (option[0].as_str(), option[1].as_str()) {
            ("--state-dir", path) if state_dir.is_none() => state_dir = Some(PathBuf::from(path)),
            ("--traffic-dir", path) if traffic_dir.is_none() && matches!(args[0].as_str(), "serve" | "serve-t3") => {
                traffic_dir = Some(std::path::Path::new(path));
            }
            _ => return Err(Failure::new("USAGE", "Invalid rca-serve options")),
        }
    }
    if !options.remainder().is_empty() {
        return Err(Failure::new("USAGE", "Expected a value for the last option"));
    }
    let dir = state_dir
        .or_else(|| env::var_os("RCA_MOBILE_STATE_DIR").map(PathBuf::from))
        .or_else(|| env::var_os("HOME").map(|p| PathBuf::from(p).join(".local/state/rca-serve")))
        .ok_or_else(|| Failure::new("USAGE", "Expected --state-dir DIR"))?;
    match args[0].as_str() {
        "serve-t3" => return t3::serve(&dir, traffic_dir),
        "pair-t3" => return t3::pair(&dir),
        _ => {}
    }
    let devices = Arc::new(rca_mobile_core::pairing::Pairing {
        store: SqlDevices::open(&dir)?,
        secrets: devices::OsSecrets,
    });
    match args[0].as_str() {
        "pair" => {
            println!("{}", json!({"code":devices.invite()?,"expiresIn":300}));
            Ok(())
        }
        "serve" => {
            let required = |name: &str| {
                env::var(name).map_err(|_| Failure::new("CONFIG", format!("{name} is required")))
            };
            let agent = Arc::new(rca::Rca {
                upstream: required("RCA_MOBILE_UPSTREAM")?,
                bearer: required("RCA_MOBILE_BEARER")?,
            });
            let address = env::var("RCA_MOBILE_BIND").unwrap_or_else(|_| "127.0.0.1:3775".into());
            let listener = tokio::net::TcpListener::bind(&address)
                .await
                .map_err(|e| Failure::new("BIND", e.to_string()))?;
            let bound = listener
                .local_addr()
                .map_err(|e| Failure::new("BIND", e.to_string()))?;
            let tap = traffic::open(traffic_dir, "rca-serve-traffic/1").map_err(|e| Failure::new("TRAFFIC", e.to_string()))?;
            let mut receipt = json!({"ready":true,"address":bound.to_string()});
            if let Some(tap) = &tap {
                receipt["trafficSocket"] = json!(tap.socket);
            }
            let shutdown = shutdown()?;
            println!("{receipt}");
            let observed = ObservedListener::new(listener, tap.as_ref().map(|tap| tap.traffic.clone()));
            axum::serve(observed, http::router(devices, agent))
                .with_graceful_shutdown(shutdown)
                .await
                .map_err(|e| Failure::new("SERVE", e.to_string()))
        }
        _ => Err(Failure::new("USAGE", "Expected serve, pair, serve-t3 or pair-t3")),
    }
}


fn shutdown() -> Result<impl std::future::Future<Output = ()>, Failure> {
    use tokio::signal::unix::{signal, SignalKind};
    let register = |kind| signal(kind).map_err(|e| Failure::new("SIGNAL", e.to_string()));
    let mut interrupt = register(SignalKind::interrupt())?;
    let mut terminate = register(SignalKind::terminate())?;
    Ok(async move {
        tokio::select! {
            _ = interrupt.recv() => {},
            _ = terminate.recv() => {},
        }
    })
}
