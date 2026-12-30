//! The remote-chat-agent service: the HTTP and WebSocket routes the flow tests in `tests/flow.rs` and `tests/log_lines.rs` pin, over the orchestration
//! engine and the opencode gateway. Standard crates carry the server, the clients and the telemetry.
//!
//! This crate holds the adapters and the front door only. The use cases, the rules and the ports they call out through are
//! `rca-service-core` (`rca_service_core::{domain, application}`); `remote-chat-agent-core` has the thread engine. Layers (enforced by
//! `pnpm run arch:services`): `infrastructure` implements the ports and `api` serves them; `main.rs` and `compose` fill `Ports` with the real adapters and
//! `api::app::App::new` wires the rest from them; the flow tests pass doubles instead.

pub mod api;
pub mod compose;
pub mod infrastructure;
pub mod ports;

use api::app::{AgentApi, Config};
use compose::thread_engine;
use infrastructure::agent_socket::AgentSockets;
use infrastructure::mcp_address::LoopbackMcp;
use infrastructure::system::SystemClock;
use infrastructure::ws_channel::ExecutorSockets;
use rca_agent_core::{DeviceBearers, Group};
use rca_service_core::application::agent_groups::problems::{ChatLifecycle, ChatThreads, Models, ProblemGroup, Problems};
use rca_group_agent::host::CliLauncher;
use rca_exec_channel::Registry;
use rca_group_accounts::{AccountsGroup, GitAiGroup, HostAccounts, HostDirs, HostLogin, ModelApi, ProviderDirs, Sessions};
use rca_group_agent::{AgentLifecycleGroup, AgentQueueGroup, AgentRequestsGroup, AgentThreadsGroup, Runner};
use rca_service_core::application::agent_groups::{RunsGroup, RunsPort, ActivityGroup, EngineThreads, FilesEditGroup, FilesGroup, ServiceGroup, StateGroup, StateHub, StateStore, StateWatchGroup, TerminalGroup, GitGroup, HostedAuthGroup, HostedCloneGroup, HostedIssueGroup, HostedProjectGroup, HostedPrGroup, ExecutorCredentials, WorkspaceGroup, WorktreesGroup, ScheduleClock, ScheduleGroup, ScheduleIds, ScheduleStore, ScheduleWatchGroup, Schedules, ThreadsTrigger, AttachmentClock, AttachmentIds, Attachments, AttachmentsGroup, BlobStore, Catalog, CatalogGroup, CatalogSpeech, StagesAttachments, PreviewGroup, PreviewSessionGroup, PreviewWatchGroup, Previews, BrowserGroup, MemoryPanes, PaneStore, Notifications, NotificationsGroup, Panes, PanesGroup};
use std::sync::Arc;

/// What the `accounts` and `git.ai` groups stand on: where the choice of the default provider is kept, and the model the service asks. The logins are the executor's.
pub struct Accounts {
    pub dirs: Arc<dyn ProviderDirs>,
    pub models: Arc<dyn ModelApi>,
}

impl Accounts {
    /// The real adapters: directories and logins under the settings' providers root (what `Processes::at` starts the CLIs with), the model over `outbound`.
    pub fn real(settings: &rca_service_core::application::settings::Settings, outbound: Arc<dyn remote_chat_agent_core::application::ports::Outbound>) -> Accounts {
        let root = settings.providers_root.as_str();
        Accounts {
            dirs: Arc::new(infrastructure::provider_dirs::ProviderFiles::at(root)),
            models: Arc::new(infrastructure::model_api::HttpModelApi::from_settings(settings, outbound)),
        }
    }
}

/// What the `schedules` groups stand on: where schedules are kept, the clock their due times are read from, and the source of their ids and tokens.
pub struct ScheduleParts {
    pub store: Arc<dyn ScheduleStore>,
    pub clock: Arc<dyn ScheduleClock>,
    pub ids: Arc<dyn ScheduleIds>,
}

impl ScheduleParts {
    /// The real adapters: the schedules in `file`, the system clock, random ids.
    pub fn real(file: std::path::PathBuf) -> ScheduleParts {
        ScheduleParts { store: Arc::new(infrastructure::schedules::ScheduleFile::at(file)), clock: Arc::new(infrastructure::schedules::SystemTime), ids: Arc::new(infrastructure::schedules::RandomIds) }
    }
}

/// What the `attachments` group stands on: where the bytes are kept, the clock their time is read from, and the source of their ids.
pub struct AttachmentParts {
    pub store: Arc<dyn BlobStore>,
    pub clock: Arc<dyn AttachmentClock>,
    pub ids: Arc<dyn AttachmentIds>,
}

impl AttachmentParts {
    /// The real adapters: a directory per attachment under `dir`, the system clock, random ids.
    pub fn real(dir: std::path::PathBuf) -> AttachmentParts {
        AttachmentParts { store: Arc::new(infrastructure::blobs::BlobDir::at(dir)), clock: Arc::new(infrastructure::blobs::SystemClock), ids: Arc::new(infrastructure::blobs::RandomIds) }
    }
}

/// What the model gateway stands on: where its tokens are kept, the keys it holds, the providers it calls, the source of its tokens, and the
/// compression sidecar (none: the stage is off unless the composition root brings one).
pub struct GatewayParts {
    pub store: Arc<dyn rca_group_gateway::TokenStore>,
    pub keys: Arc<dyn rca_group_gateway::KeySource>,
    pub upstream: Arc<dyn rca_group_gateway::Upstream>,
    pub ids: Arc<dyn rca_group_gateway::Ids>,
    pub headroom: Option<Arc<dyn rca_group_gateway::Compressor>>,
}

impl GatewayParts {
    /// The real adapters: tokens in memory as digests, keys from the environment, providers over HTTP, tokens from the system's randomness.
    pub fn real() -> GatewayParts {
        GatewayParts { store: Arc::new(infrastructure::gateway_tokens::MemoryGrants::default()), keys: Arc::new(infrastructure::gateway_upstream::EnvKeys), upstream: Arc::new(infrastructure::gateway_upstream::HttpUpstream::default()), ids: Arc::new(infrastructure::gateway_tokens::RandomTokens), headroom: None }
    }
}

/// The agent API `/agent/v1` answers: the one list of groups, built here for `main` and for the flow tests alike so a registration cannot differ
/// between them. the `service.activity` sub-group keeps client leases; `state` and `state.watch` share one hub, so a watcher sees every write; `service.status` lists each group once it serves all of its methods; `workspace` answers what it serves but stays unlisted
/// until the rest of its owner set (`workspace.activate`, `repo.hooks`) is served. `accounts` (provider logins, usage) and `git.ai` (commit messages) stand on `accounts`: directories of the providers, their login commands and a model API. `agent.threads` and its three sub-groups, `agent.requests`, `agent.queue` and `agent.lifecycle`, share one
/// runner of the CLIs `launcher` starts (at the workspace host), against a thread engine of its own; the runner also answers the MCP tools that wait for a person.
#[allow(clippy::too_many_arguments)]
pub fn agent_api(config: &Config, launcher: Arc<dyn CliLauncher>, state: Arc<dyn StateStore>, bearers: Arc<dyn DeviceBearers>, accounts: Accounts, schedule_parts: ScheduleParts, attachment_parts: AttachmentParts, speech: Arc<dyn CatalogSpeech>, gateway_parts: GatewayParts, runs: Arc<dyn RunsPort>, reader: Option<(Models, String, Arc<dyn StateStore>)>) -> AgentApi {
    let executors: Arc<Registry> = Arc::new(match &config.state_dir {
        Some(dir) => Registry::with_ledger(Arc::new(infrastructure::workspace_ledger::WorkspaceFile::at(std::path::Path::new(dir).join("agent-api").join("workspaces.json")))),
        None => Registry::default(),
    });
    let reader_engine = thread_engine(config);
    let threads = Arc::new(EngineThreads::new(reader_engine.clone()));
    let mcp = Arc::new(LoopbackMcp::new(config.port).with_public(config.agent_public_url.clone()));
    let model_gateway = {
        let gateway = rca_group_gateway::Gateway::new(gateway_parts.store, gateway_parts.keys, gateway_parts.upstream, gateway_parts.ids);
        Arc::new(match gateway_parts.headroom {
            Some(compressor) => gateway.with_headroom(rca_group_gateway::Rule::any(), compressor),
            None => gateway,
        })
    };
    let runner = Runner::with_gateway(threads.clone(), executors.clone(), launcher, mcp.clone(), Arc::new(infrastructure::gateway_turns::GatewayTurns::new(model_gateway.clone(), mcp.clone())));
    runner.sessions().set_idle(config.claude_idle, config.codex_idle, config.opencode_idle);
    let hub = Arc::new(StateHub::from_base(state, config.state_seq_base));
    let attachments = Attachments::new(attachment_parts.store, attachment_parts.clock, attachment_parts.ids, executors.clone());
    let agent_threads = Arc::new(AgentThreadsGroup::with_runner(runner.clone()).with_staging(Arc::new(StagesAttachments::new(attachments.clone()))));
    let lifecycle = Arc::new(AgentLifecycleGroup::new(runner.clone()));
    let ask_threads = (agent_threads.clone(), lifecycle.clone(), runner.engine().clone());
    let schedules = Schedules::new(schedule_parts.store, schedule_parts.clock, schedule_parts.ids, Arc::new(ThreadsTrigger::new(agent_threads.clone(), runner.engine().clone())), config.state_seq_base);
    if let Err(failure) = schedules.recover() {
        rca_service_core::application::log::error!("schedules.recover_failed", code = failure.code, message = failure.message);
    }
    let notifications = {
        let h = infrastructure::ambient::random_hex(16);
        Notifications::new(Arc::new(SystemClock), format!("{}-{}-4{}-8{}-{}", &h[0..8], &h[8..12], &h[13..16], &h[17..20], &h[20..32]))
    };
    let pane_store: Arc<dyn PaneStore> = match &config.state_dir {
        Some(dir) => Arc::new(infrastructure::panes::PaneFile::at(std::path::Path::new(dir).join("agent-api").join("panes.json"))),
        None => Arc::new(MemoryPanes::default()),
    };
    let panes = Panes::new(Arc::new(SystemClock), pane_store, runner.engine().clone());
    {
        let (journal, marks, engine) = (notifications.clone(), panes.clone(), runner.engine().clone());
        runner.engine().on_recorded(Arc::new(move |thread, _turn, event| {
            marks.hear(thread, event);
            journal.hear(engine.as_ref(), thread, event);
        }));
    }
    let previews = Previews::new(Arc::new(infrastructure::previews::SystemClock), Arc::new(infrastructure::previews::RandomIds), config.state_seq_base);
    let browser = Arc::new(BrowserGroup::new(executors.clone(), config.browser));
    let mut groups: Vec<Arc<dyn Group>> = vec![
        Arc::new(ServiceGroup),
        Arc::new(ActivityGroup::new(Arc::new(SystemClock))),
        Arc::new(StateGroup::new(hub.clone())),
        Arc::new(StateWatchGroup::new(hub)),
        Arc::new(FilesGroup::new(executors.clone())),
        Arc::new(FilesEditGroup::new(executors.clone())),
        Arc::new(WorkspaceGroup::new(executors.clone())),
        Arc::new(WorktreesGroup::new(executors.clone())),
        Arc::new(match &config.state_dir {
            Some(dir) => TerminalGroup::new(executors.clone(), Arc::new(SystemClock)).with_sleep_store(Arc::new(infrastructure::sleeping::SleepFile::at(std::path::Path::new(dir).join("agent-api").join("sleeping-terminals.json")))),
            None => TerminalGroup::new(executors.clone(), Arc::new(SystemClock)),
        }),
        Arc::new(GitGroup::new(executors.clone())),
        Arc::new(HostedPrGroup::new(executors.clone())),
        Arc::new(HostedIssueGroup::new(executors.clone())),
        Arc::new(HostedProjectGroup::new(executors.clone())),
        Arc::new(HostedCloneGroup::new(executors.clone())),
        Arc::new(HostedAuthGroup::new(executors.clone(), Arc::new(ExecutorCredentials::new(executors.clone())))),
        Arc::new(GitAiGroup::new(executors.clone(), accounts.models.clone())),
        Arc::new(AccountsGroup::new(Arc::new(Sessions::new(Arc::new(HostDirs::new(executors.clone(), accounts.dirs)), Arc::new(HostLogin::new(executors.clone())))), Arc::new(HostAccounts::new(executors.clone())))),
        agent_threads.clone(),
        Arc::new(AgentRequestsGroup::new(runner.clone())),
        Arc::new(AgentQueueGroup::new(runner.clone())),
        lifecycle.clone(),
        Arc::new(ScheduleGroup::new(schedules.clone())),
        Arc::new(ScheduleWatchGroup::new(schedules.clone())),
        Arc::new(AttachmentsGroup::new(attachments)),
        Arc::new(CatalogGroup::new(Catalog::new(executors.clone(), Arc::new(infrastructure::catalog::SystemClock), speech, config.opencode_models.as_deref()))),
        Arc::new(RunsGroup::new(runs)),
        Arc::new(PreviewGroup::new(executors.clone())),
        Arc::new(PreviewSessionGroup::new(previews.clone()).with_browser(browser.clone())),
        Arc::new(PreviewWatchGroup::new(previews)),
        browser,
        Arc::new(NotificationsGroup::new(notifications)),
        Arc::new(PanesGroup::new(panes)),
    ];
    let mobile_chat = reader.map(|(models, workspace, store)| {
        let problems = Problems::new(threads.clone(), store, models, workspace).expect("reader state must be readable");
        let slot = groups.iter_mut().find(|g| g.name() == agent_threads.name()).expect("threads group");
        *slot = Arc::new(ChatThreads(agent_threads, problems.clone()));
        let slot = groups.iter_mut().find(|g| g.name() == lifecycle.name()).expect("lifecycle group");
        *slot = Arc::new(ChatLifecycle(lifecycle, problems.clone()));
        groups.push(Arc::new(ProblemGroup(problems.clone())));
        Arc::new(rca_service_core::application::agent_groups::problems::MobileChat::new(problems,reader_engine))
    });
    AgentApi { mobile_chat, ask_threads, sockets: Arc::new(ExecutorSockets::new(executors.clone())), agent_socket: Arc::new(AgentSockets), executors, bearers, mcp, threads, tools: runner, model_gateway, groups: rca_agent_core::AgentApi::new(groups).expect("the groups registered here do not clash"), schedules }
}
