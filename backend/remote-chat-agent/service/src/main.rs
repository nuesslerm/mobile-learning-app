#[path = "infrastructure/traffic.rs"]
mod traffic;

use model_sources::ModelsDev;
use rca_service::{agent_api, Accounts, AttachmentParts, GatewayParts, ScheduleParts};
use rca_service::api::app::{App, Config};
use rca_service::infrastructure::device_bearers::BearerFile;
use rca_service::api::routes;
use rca_service::compose;
use rca_service::infrastructure::model_tables::LookedUpModels;
use rca_service::infrastructure::system::SystemClock;
use rca_service_core::application::ports::models::Freshness;
use rca_service_core::application::ports::Ports;
use rca_service_core::infrastructure::OneShotRuns;
use rca_service_log as log;
use rca_service::infrastructure::env::ProcessEnv;
use rca_service::infrastructure::{ledger_file, outbound, secrets};
use remote_chat_agent_host::{Documents, HostFiles, Hosts, System};
use rca_service_core::application::ports::environment::Environment as _;
use service_kit::{heartbeat, shutdown};
use axum::serve::ListenerExt;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

#[tokio::main(flavor = "multi_thread", worker_threads = 2)]
async fn main() -> ExitCode {
    log::install_clock(|| std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64));
    // The compose healthcheck runs this binary, so the image needs no curl.
    if std::env::args().nth(1).as_deref() == Some("--healthcheck") {
        let port = ProcessEnv.settings().port;
        return healthcheck(port).await;
    }
    // The order the Node entry has: the vault fills what the container was not given, logging is wired, then the gate, then the port.
    secrets::load().await;
    let extra_secrets = secrets::env_vars().iter().filter_map(|name| ProcessEnv.var(name)).filter(|value| value.chars().count() >= 8).collect();
    let telemetry = if let Ok(endpoint) = std::env::var("WF_PERFORMANCE_ENDPOINT") {
        use service_kit::telemetry;
        let (dispatch, exporter) = telemetry::build(telemetry::source!("remote-chat-agent"), extra_secrets, Some(telemetry::Destination::new(endpoint, "")));
        tracing::dispatcher::set_global_default(dispatch).expect("install the performance subscriber");
        exporter
    } else {
        service_kit::telemetry::init!("remote-chat-agent", extra_secrets)
    };
    let config = Config::from_env(&ProcessEnv);
    let port = config.port;
    let bind = ProcessEnv.var("RCA_BIND").unwrap_or_else(|| "0.0.0.0".into());
    let listener = match tokio::net::TcpListener::bind((bind.as_str(), port)).await {
        Ok(listener) => listener,
        Err(e) => {
            log::error!("server.bind.failed", port = port, error = e.to_string());
            return ExitCode::FAILURE;
        }
    };
    let traffic = match std::env::var_os("RCA_TRAFFIC_DIR").map(|dir| traffic::Tap::open(std::path::Path::new(&dir))).transpose() {
        Ok(tap) => tap,
        Err(error) => {
            log::error!("server.traffic.failed", error = error.to_string());
            return ExitCode::FAILURE;
        }
    };
    if let Some(tap) = &traffic {
        log::info!("server.traffic.listening", socket = tap.socket().display().to_string());
    }
    log::info!("server.listening", host = bind, port = port);
    let settings = ProcessEnv.settings();
    let outbound = Arc::new(outbound::Reqwest::default());
    let commands = Arc::new(System);
    let env = Arc::new(ProcessEnv);
    let ask_threads = Arc::new(rca_service_core::application::ports::thread_turns::ThreadSlot::default());
    let ask_workspace = std::env::var("RCA_ASK_EXECUTOR").ok().filter(|w| !w.is_empty());
    let ask_thread_workspace = ask_workspace.clone();
    let ask_executor = ask_workspace.clone().map(rca_service::infrastructure::exec_ports::AskExecutor::new);
    let exec_opencode = Arc::new(rca_service::infrastructure::exec_opencode::ExecOpencode::new(ask_workspace));
    let transport: Arc<dyn remote_chat_agent_core::application::ports::Opencode> = exec_opencode.clone();
    let client = compose::opencode_client(transport, env.clone());
    let (orch, gateway) = compose::orchestration(&config, &client, env.as_ref());
    let (ask_commands, ask_files): (Arc<dyn remote_chat_agent_core::application::ports::Commands>, Arc<dyn remote_chat_agent_core::application::ports::WorkspaceFiles>) = match &ask_executor {
        Some(at) => (Arc::new(rca_service::infrastructure::exec_ports::ExecCommands::new(at.clone())), Arc::new(rca_service::infrastructure::exec_ports::ExecFiles::new(at.clone(), tokio::runtime::Handle::current()))),
        None => (commands.clone(), Arc::new(HostFiles)),
    };
    let kept_models = config.state_dir.as_ref().map_or_else(|| std::env::temp_dir().join(format!("rca-service-{}", std::process::id())), PathBuf::from).join("models.json");
    let models = Arc::new(LookedUpModels::new(Box::new(ModelsDev::default()), ask_commands.clone(), tokio::runtime::Handle::current(), kept_models, Arc::new(SystemClock)));
    let ports = Ports { ask_commands, ask_files, client, orch, gateway, commands: commands.clone(), outbound: outbound.clone(), documents: Arc::new(Documents::new(commands.clone(), &settings)), speech: Arc::new(remote_chat_agent_speech::Speech::new(outbound.clone(), commands.clone(), env.clone())), ledgers: Arc::new(ledger_file::FileLedgers::new(ProcessEnv.home_dir().join(".local/state/rca"))), files: Arc::new(HostFiles), hosts: Arc::new(Hosts::with_threads(ask_threads.clone())), models, env };
    let speech_engine = match remote_chat_agent_speech::resolve_engine(&settings.stt) {
        remote_chat_agent_speech::Engine::Sidecar(_) => "sidecar",
        remote_chat_agent_speech::Engine::Groq { .. } => "groq",
        remote_chat_agent_speech::Engine::WhisperCpp => "whisper-cpp",
    };
    let state = Arc::new(rca_service::infrastructure::agent_state::StateFile::at(ProcessEnv.home_dir().join(".local/state/rca/agent-state.json")));
    let bearers = Arc::new(BearerFile::at(ProcessEnv.home_dir().join(".local/state/rca/device-bearers.json")));
    let schedule_parts = ScheduleParts::real(ProcessEnv.home_dir().join(".local/state/rca/schedules.json"));
    let attachment_parts = AttachmentParts::real(ProcessEnv.home_dir().join(".local/state/rca/attachments"));
    let reader = if let Some(at) = &ask_executor {
        let workspace = at.workspace().to_owned();
        let models = rca_service::infrastructure::reader_claude::models(at.clone());
        let store: Arc<dyn rca_service_core::infrastructure::StateStore> =
            match rca_service::infrastructure::agent_state::ReaderFiles::open(ProcessEnv.home_dir().join(".local/state/rca/problems.json")) {
                Ok(files) => Arc::new(files),
                Err(error) => {
                    log::error!("reader.open_failed", error = error);
                    return ExitCode::FAILURE;
                }
            };
        Some((models, workspace, store))
    } else { None };
    let reader_route = reader.as_ref().map(|(models, _, _)| {
        rca_service::infrastructure::reader_claude::route(models)
    });
    let agent_api = agent_api(&config, Arc::new(rca_group_agent::host::AtWorkspace), state, bearers, Accounts::real(&settings, outbound), schedule_parts, attachment_parts, Arc::new(rca_service::infrastructure::catalog::SpeechOver::new(ports.speech.clone(), speech_engine)), GatewayParts::real(), Arc::new(OneShotRuns::new((&ports).into())), reader);
    exec_opencode.bind(agent_api.executors.clone());
    if let Some(at) = &ask_executor {
        at.bind(agent_api.executors.clone());
    }
    if let Some(workspace) = ask_thread_workspace {
        let (group, lifecycle, engine) = agent_api.ask_threads.clone();
        ask_threads.bind(Arc::new(rca_service_core::infrastructure::ThreadAsk::new(group, lifecycle, engine, workspace, Duration::from_secs(600))));
    }
    let mut app = App::new(config, ports, agent_api);
    if app.ws_context().reader.is_some() {
        app.reader_route = reader_route;
    }
    let app = Arc::new(app);
    let mut router = routes::router(app.clone());
    if let Some(port) = ProcessEnv.var("RCA_READER_PORT") {
        let devices = Arc::new(BearerFile::at(ProcessEnv.home_dir().join(".local/state/rca/reader-bearers.json")));
        let tickets = Arc::new(BearerFile::at(ProcessEnv.home_dir().join(".local/state/rca/reader-tickets.json")));
        let (public, migration) = match routes::reader::routers(app.clone(), devices, tickets, ProcessEnv.var("RCA_READER_ORIGIN")) {
            Ok(routes) => routes,
            Err(error) => {
                log::error!("reader.config.failed", error = error);
                return ExitCode::FAILURE;
            }
        };
        let Ok(port) = port.parse::<u16>() else { return ExitCode::FAILURE };
        let socket = match tokio::net::TcpListener::bind(("127.0.0.1", port)).await {
            Ok(socket) => socket,
            Err(error) => {
                log::error!("reader.bind.failed", error = error.to_string());
                return ExitCode::FAILURE;
            }
        };
        router = router.merge(migration);
        tokio::spawn(async move {
            if let Err(error) = axum::serve(socket, public.into_make_service_with_connect_info::<SocketAddr>()).await {
                log::error!("reader.serve.failed", error = error.to_string());
            }
        });
    }
    app.start();
    heartbeat::spawn("remote-chat-agent.heartbeat");
    let schedules = Arc::clone(&app.schedules);
    tokio::spawn(async move {
        let mut every = tokio::time::interval(Duration::from_secs(5));
        loop {
            every.tick().await;
            schedules.tick().await;
        }
    });
    let table = Arc::clone(&app);
    tokio::spawn(async move {
        // not at the start: the executor that holds the logins connects after it
        let hour = Duration::from_secs(60 * 60);
        let mut hourly = tokio::time::interval_at(tokio::time::Instant::now() + hour, hour);
        loop {
            hourly.tick().await;
            let _ = table.runs.models(Freshness::Today).await;
        }
    });
    let reaper = Arc::clone(&app);
    tokio::spawn(async move {
        let mut hourly = tokio::time::interval(Duration::from_secs(60 * 60));
        loop {
            hourly.tick().await;
            let _ = reaper.runs.sweep().await;
        }
    });

    let listener = traffic::ObservedListener::new(listener, traffic.as_ref()).tap_io(|_| {});
    let served = axum::serve(listener, router.into_make_service_with_connect_info::<SocketAddr>()).with_graceful_shutdown(shutdown::requested()).await;
    if let Err(error) = &served {
        log::error!("server.failed", error = error.to_string());
    }
    let _ = tokio::task::spawn_blocking(move || telemetry.shutdown()).await;
    if served.is_ok() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// The container healthcheck: success when the service on this host answers `/health`.
async fn healthcheck(port: u16) -> ExitCode {
    let answered = reqwest::Client::new().get(format!("http://127.0.0.1:{port}/health")).timeout(Duration::from_secs(3)).send().await.is_ok_and(|response| response.status().is_success());
    if answered {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
