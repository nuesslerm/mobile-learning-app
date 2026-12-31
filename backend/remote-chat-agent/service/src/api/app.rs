//! The service's shared state: its configuration and everything the routes reach (the two engines, opencode, the planner, the stores),
//! built from the configuration and the ports. `main` passes the real clients; the flow tests pass doubles. Built inside the runtime,
//! since the orchestrators and the edit-stats writer spawn tasks.

use super::{cors, ws};
use rca_service_core::application::edit_stats::EditStats;
use rca_service_core::application::environment::Environment;
use rca_service_core::application::ports::{Gateway, Ports};
use remote_chat_agent_core::application::ports::{Commands, DocumentText, Ledgers, Outbound, SpeechToText};
use rca_service_core::application::ask::Ask;
use rca_service_core::application::voice_planner::Planner;
use rca_service_core::application::opencode_client::Client;
use crate::ports::{AgentSocketPort, ExecutorSocketPort, McpAddress};
use rca_agent_core::DeviceBearers;
use rca_service_core::application::agent_groups::EngineThreads;
use rca_exec_channel::mcp::ServiceTools;
use rca_exec_channel::Registry;
use remote_chat_agent_core::infrastructure::orchestrator::Orchestrator;
use std::sync::Arc;
use std::time::Duration;

/// What the composition root registers on `/agent/v1`: the executors the groups reach (the same ones `/exec/v2` and `/mcp` use), the device
/// bearers that open the socket, the address of the MCP server a turn's CLI is given, the thread engine's adapter (which the service starts), and the groups.
pub struct AgentApi {
    pub mobile_chat: Option<Arc<rca_service_core::application::agent_groups::problems::MobileChat>>,
    pub executors: Arc<Registry>,
    pub bearers: Arc<dyn DeviceBearers>,
    pub mcp: Arc<dyn McpAddress>,
    pub sockets: Arc<dyn ExecutorSocketPort>,
    pub agent_socket: Arc<dyn AgentSocketPort>,
    pub threads: Arc<EngineThreads>,
    /// The tools of a thread's MCP server that the service answers itself (`approval_prompt`, `ask_user`).
    pub tools: Arc<dyn ServiceTools>,
    pub groups: rca_agent_core::AgentApi,
    /// A model turn run on the thread backend: the agent group's methods, the lifecycle group that deletes the thread afterwards, and the engine whose log they write.
    pub ask_threads: (Arc<rca_group_agent::AgentThreadsGroup>, Arc<rca_group_agent::AgentLifecycleGroup>, Arc<dyn rca_group_agent::ThreadEngine>),
    /// The schedules the `schedules` groups answer for, which the clock tick and the webhook route reach too.
    pub schedules: Arc<rca_service_core::application::agent_groups::Schedules>,
    /// The model gateway `/gateway` answers for.
    pub model_gateway: Arc<rca_group_gateway::Gateway>,
}

pub struct Config {
    pub port: u16,
    pub allowed_origins: Vec<String>,
    /// `CHAT_AGENT_API_SECRET`; routes that check it refuse everything when it is not set.
    pub api_secret: Option<String>,
    pub commit: String,
    /// `RCA_DEFAULT_CWD`: the directory sessions are created in, mounted at the same path in this container and opencode's.
    pub default_cwd: String,
    /// `OPENCODE_HARD_TIMEOUT_MS`: how long a chat turn may take before its stream ends with a retryable error.
    pub hard_timeout_ms: u64,
    /// `RCA_STATE_DIR`: where the thread view's event log lives; memory only when unset.
    pub state_dir: Option<String>,
    /// `RCA_EXEC_ROOT`: the directory a turn's CLI starts in, and the root the diff viewer keeps its paths under.
    pub exec_root: String,
    /// How often a WebSocket connection is pinged.
    pub heartbeat: Duration,
    /// Requests one caller may make per minute.
    pub requests_per_minute: u32,
    /// Where the state streams' `seq` counts from: above any `seq` an earlier run gave out, so a follower of one is reset.
    pub state_seq_base: u64,
    /// `AGENT_PUBLIC_URL`: the address of this service as a workspace host reaches it, which a CLI there is told for the service's tool server.
    pub agent_public_url: Option<String>,
    /// `RCA_CODEX_IDLE_SECS`: how long Codex's server at a workspace host may stay up with no turn running (zero: for ever).
    pub codex_idle: Duration,
    /// `RCA_CLAUDE_IDLE_SECS`: the same for a Claude Code process.
    pub claude_idle: Duration,
    /// `RCA_OPENCODE_IDLE_SECS`: the same for opencode's server.
    pub opencode_idle: Duration,
    pub opencode_models: Option<String>,
    /// `RCA_BROWSER`: whether the `browser` group answers or refuses every method.
    pub browser: bool,
}

impl Config {
    pub fn from_env(env: &dyn Environment) -> Self {
        let s = env.settings();
        Self {
            port: s.port,
            allowed_origins: cors::parse_allowed_origins(s.allowed_origins.as_deref()),
            api_secret: s.api_secret,
            commit: s.git_commit,
            default_cwd: s.default_cwd.unwrap_or_else(|| env.current_dir_or("/")),
            hard_timeout_ms: s.hard_timeout_ms,
            state_dir: s.state_dir,
            exec_root: s.exec_root,
            heartbeat: ws::HEARTBEAT_INTERVAL,
            requests_per_minute: crate::api::routes::REQUESTS_PER_MINUTE,
            agent_public_url: s.agent_public_url,
            codex_idle: Duration::from_secs(s.codex_idle_secs),
            claude_idle: Duration::from_secs(s.claude_idle_secs),
            opencode_idle: Duration::from_secs(s.opencode_idle_secs),
            opencode_models: s.rca_opencode_models,
            browser: s.browser,
            state_seq_base: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_micros() as u64),
        }
    }
}

pub struct App {
    pub config: Config,
    /// The machine's environment the routes read their settings from.
    pub env: Arc<dyn Environment>,
    pub opencode: Client,
    /// Every program the routes run.
    pub commands: Arc<dyn Commands>,
    /// Every HTTP service besides opencode the routes post to.
    pub outbound: Arc<dyn Outbound>,
    /// The shared pool cooldowns a one-shot run reads and writes.
    pub ledgers: Arc<dyn Ledgers>,
    pub files: Arc<dyn remote_chat_agent_core::application::ports::WorkspaceFiles>,
    /// What the one-shot ladder reads and writes its staging, run log and ledger files with, and runs its diff stat with.
    pub ask_files: Arc<dyn remote_chat_agent_core::application::ports::WorkspaceFiles>,
    pub ask_commands: Arc<dyn Commands>,
    pub hosts: Arc<dyn rca_service_core::application::runs::RunHosts>,
    /// Text out of the PDFs, Word documents and pictures the routes and attachments read.
    pub documents: Arc<dyn DocumentText>,
    /// The words in a recording.
    pub speech: Arc<dyn SpeechToText>,
    pub edit_stats: EditStats,
    /// The engine behind the thread view, `/api/control` and `/api/question`: on disk when a state directory is configured.
    pub orch: Arc<Orchestrator>,
    /// opencode as the routes that name a session directly use it.
    pub gateway: Arc<dyn Gateway>,
    /// The voice-edit planner and the opencode sessions it holds between turns.
    pub planner: Planner,
    /// One question to a model through the ladder.
    pub ask: Ask,
    /// `/exec/v2`: the executor channel open for each workspace.
    pub executors: Arc<Registry>,
    /// The sockets executors connect on, each the channel of its workspace in `executors`.
    pub sockets: Arc<dyn ExecutorSocketPort>,
    /// The groups `/agent/v1` answers with, as the composition root registered them.
    pub agent_groups: rca_agent_core::AgentApi,
    /// The schedules: `main` runs their clock, and `/hooks/v1/schedules` starts their webhook runs.
    pub schedules: Arc<rca_service_core::application::agent_groups::Schedules>,
    /// The device bearers that open `/agent/v1/socket`, and that the service secret mints and revokes.
    pub bearers: Arc<dyn DeviceBearers>,
    /// The pairing codes open for redeeming.
    pub invites: Arc<rca_agent_core::Invites>,
    /// What answers the MCP tools that wait for a person.
    pub service_tools: Arc<dyn ServiceTools>,
    /// The model gateway the CLIs of API-key turns call (`/gateway/{provider}`).
    pub model_gateway: Arc<rca_group_gateway::Gateway>,
    /// The agent API's thread engine, which `start` brings up and settles the turns a crash left running.
    agent_threads: Arc<EngineThreads>,
    /// Where a CLI of this host reaches a thread's MCP server (the port the listener bound, once it did).
    mcp: Arc<dyn McpAddress>,
    agent_socket: Arc<dyn AgentSocketPort>,
    /// The WebSocket transport's shared state.
    ws: Arc<ws::Context>,
}

impl App {
    /// `agent_api` is what the composition root registered on `/agent/v1`.
    pub fn new(config: Config, ports: Ports, agent_api: AgentApi) -> Self {
        let client = ports.client;
        let orch = ports.orch;
        let ask = Ask::new(client.clone(), Arc::clone(&ports.ask_commands), Arc::clone(&ports.ledgers), Arc::clone(&ports.ask_files), Arc::clone(&ports.hosts), orch.engine.ids());
        let planner = Planner::new(client.clone(), ask.clone());
        let reader = config.api_secret.as_ref().filter(|s| !s.is_empty()).and(agent_api.mobile_chat);
        let ws = Arc::new(ws::Context { reader, orch: Arc::clone(&orch), opencode: client.clone(), version: "1.0.0", secret: config.api_secret.clone(), heartbeat: config.heartbeat });
        let edit_stats = EditStats::new(rca_service_core::application::edit_stats::host_name(ports.files.as_ref()));
        Self { config, env: ports.env, opencode: client, commands: ports.commands, outbound: ports.outbound, ledgers: ports.ledgers, files: ports.files, ask_files: ports.ask_files, ask_commands: ports.ask_commands, hosts: ports.hosts, ask, documents: ports.documents, speech: ports.speech, edit_stats, orch, gateway: ports.gateway, planner, executors: agent_api.executors, sockets: agent_api.sockets, agent_socket: agent_api.agent_socket, agent_groups: agent_api.groups, schedules: agent_api.schedules, bearers: agent_api.bearers, invites: Arc::default(), service_tools: agent_api.tools, model_gateway: agent_api.model_gateway, agent_threads: agent_api.threads, mcp: agent_api.mcp, ws }
    }

    /// Loads the threads on disk and interrupts the turns a crash left running.
    pub fn start(&self) {
        match self.orch.engine.start() {
            Ok(stale) => self.orch.recover(stale),
            Err(e) => rca_service_core::application::log::error!("engine.start_failed", err = e),
        }
        match self.agent_threads.start() {
            Ok(interrupted) => rca_service_core::application::log::info!("agent_threads.started", interrupted = interrupted),
            Err(e) => rca_service_core::application::log::error!("agent_threads.start_failed", err = e),
        }
    }

    /// Records the port the listener bound (a flow binds port 0).
    pub fn listening_on(&self, port: u16) {
        self.mcp.listening_on(port);
    }

    /// Where a CLI on this host reaches the thread's MCP server.
    pub fn mcp_url(&self, thread: &str) -> String {
        self.mcp.url(thread)
    }

    /// Serves an upgraded agent API socket until it closes: its requests answered by the registered groups, the streams they open pushed on it.
    pub async fn serve_agent_socket(&self, socket: axum::extract::ws::WebSocket) {
        self.agent_socket.serve(&self.agent_groups, rca_agent_core::Build { version: env!("CARGO_PKG_VERSION"), commit: &self.config.commit }, socket).await;
    }

    pub fn ws_context(&self) -> Arc<ws::Context> {
        Arc::clone(&self.ws)
    }
}
