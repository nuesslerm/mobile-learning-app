//! What the groups share to run a thread's turns: the CLI of a turn and its executor, the turns in flight and the requests a turn waits on.
//! Starting a turn, steering, stopping one and starting the queue's next prompt are all here.
use agent_api_agent::lifecycle::ThreadState;
use agent_api_agent::queue::QueueItem;
use agent_api_agent::{code, message, FinishReason, Role, Status, ThreadEvent, ThreadView};
use agent_api_proto::Event;
use crate::application::edit_holds::EditHolds;
use crate::application::ports::McpEndpoint;
use crate::application::ports::engine::{Command, ThreadEngine};
use crate::application::ports::gateway::TurnGateway;
use crate::application::ports::launcher::CliLauncher;
use crate::application::prepared::{with_context, Prepared};
use crate::application::refusal::Refusal;
use crate::application::turns::InFlight;
use crate::application::waiting::Waiting;
use rca_cli_driver::domain::{Driver, ToolServer, TurnRequest, Verdict};
use rca_cli_driver::infrastructure::claude_sessions::ClaudeSessions;
use rca_cli_driver::infrastructure::sessions::Sessions;
use rca_exec_channel::Executors;
use std::sync::{Arc, Weak};

/// What a turn runs with.
#[derive(Debug, Clone, PartialEq)]
pub struct TurnInput {
    pub workspace: String,
    pub driver: String,
    pub model: Option<String>,
    pub prompt: String,
    pub runtime_mode: Option<String>,
    pub interaction_mode: Option<String>,
    pub provider_events: bool,
    pub goal_objective: Option<String>,
    pub resume_goal: bool,
    pub goal_control: Option<rca_cli_driver::domain::GoalControl>,
    pub reasoning_effort: Option<String>,
    pub fast_mode: Option<bool>,
}

/// What a turn needs to know of its thread before it exists as far as the engine goes: the model it defaults to, and whether it already runs one.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Known {
    pub model: Option<String>,
    pub running: bool,
}

impl Known {
    pub(crate) fn of(thread: &ThreadView) -> Known {
        Known { model: thread.model.clone(), running: thread.status == Status::Running }
    }
}

pub struct TurnRunner {
    engine: Arc<dyn ThreadEngine>,
    executors: Arc<dyn Executors>,
    /// The live sessions of the CLIs (Claude Code, Codex, opencode).
    sessions: Arc<Sessions>,
    mcp: Arc<dyn McpEndpoint>,
    launcher: Arc<dyn CliLauncher>,
    /// The token each running turn gave its CLI for the service's tool server: the CLI may run on another host than the service.
    mcp_tokens: std::sync::Mutex<std::collections::HashMap<String, String>>,
    gateway: Arc<dyn TurnGateway>,
    in_flight: Arc<InFlight>,
    waiting: Waiting,
    edit_holds: std::sync::Mutex<EditHolds>,
    me: Weak<TurnRunner>,
}

impl TurnRunner {
    /// A runner whose turns go through `gateway` when it routes them.
    pub fn new(engine: Arc<dyn ThreadEngine>, executors: Arc<dyn Executors>, launcher: Arc<dyn CliLauncher>, mcp: Arc<dyn McpEndpoint>, gateway: Arc<dyn TurnGateway>) -> Arc<TurnRunner> {
        let journal = engine.clone();
        let claude = ClaudeSessions::reporting_tasks(move |thread, task| {
            let call = format!("claude-task:{}:{}:{}", task.turn, task.provider_run.as_deref().unwrap_or_default(), task.id);
            let mut output = task.summary;
            if let Some(stdout) = task.stdout {
                if !stdout.text.is_empty() {
                    output.push_str("\n\n");
                    output.push_str(&stdout.text);
                }
                if stdout.truncated {
                    output.push_str("\n[Background stdout truncated]");
                }
            }
            let events = [
                ThreadEvent::ToolStarted { call: call.clone(), tool: "Background task".into(), args: serde_json::json!({"taskId": task.id}) },
                ThreadEvent::ToolOutput { call: call.clone(), stream: agent_api_agent::OutputStream::Stdout, data: output },
                ThreadEvent::ToolFinished { call, ok: task.status == "completed", result: serde_json::json!({"status": task.status}) },
            ];
            for event in events {
                if let Err(error) = journal.record(thread, Some(&task.turn), event) {
                    tracing::warn!(event = "claude.task_completion_record_failed", thread, turn = %task.turn, error = %error.0);
                    break;
                }
            }
        });
        let sessions = Arc::new(Sessions::new(claude));
        let runner = Arc::new_cyclic(|me| TurnRunner { engine, executors, sessions, mcp, launcher, mcp_tokens: Default::default(), gateway, in_flight: Arc::new(InFlight::default()), waiting: Waiting::default(), edit_holds: Default::default(), me: me.clone() });
        let me = Arc::downgrade(&runner);
        runner.engine.on_settled(Arc::new(move |thread| {
            if let Some(runner) = me.upgrade() {
                runner.resume_queue_later(thread);
            }
        }));
        runner
    }

    pub(crate) fn engine(&self) -> &Arc<dyn ThreadEngine> {
        &self.engine
    }

    pub(crate) fn executors(&self) -> &Arc<dyn Executors> {
        &self.executors
    }

    /// The turn the thread runs, for the envelope of what it asks.
    pub(crate) fn asking_turn(&self, thread: &str) -> Option<String> {
        self.engine.get(thread).ok().flatten().and_then(|view| view.turn)
    }

    /// The live sessions of the CLIs that stay up between turns: how long an idle one is kept is set on it.
    pub(crate) fn sessions(&self) -> &Arc<Sessions> {
        &self.sessions
    }

    pub(crate) fn launcher(&self) -> &Arc<dyn CliLauncher> {
        &self.launcher
    }

    pub(crate) fn mcp_url(&self, thread: &str) -> String {
        self.mcp.url(thread)
    }

    /// The token the thread's turn gives its CLI for the tool server, made when the turn first asks and gone when the turn is over (a live CLI keeps the one
    /// its process started with, so the token stays while the process does).
    pub(crate) fn mcp_token(&self, thread: &str) -> String {
        let mut tokens = self.mcp_tokens.lock().unwrap_or_else(|p| p.into_inner());
        tokens.entry(thread.to_string()).or_insert_with(|| uuid::Uuid::new_v4().simple().to_string()).clone()
    }

    /// Whether `presented` is the token of the thread's running turn, or of its live process.
    pub(crate) fn admits_mcp(&self, thread: &str, presented: &str) -> bool {
        let held = self.mcp_tokens.lock().unwrap_or_else(|p| p.into_inner()).get(thread).is_some_and(|t| t == presented);
        held && (self.in_flight.running(thread).is_some() || self.sessions.alive(thread))
    }

    pub(crate) fn waiting(&self) -> &Waiting {
        &self.waiting
    }

    pub(crate) fn in_flight(&self) -> &Arc<InFlight> {
        &self.in_flight
    }

    fn arc(&self) -> Arc<TurnRunner> {
        self.me.upgrade().expect("a runner lives as long as the groups that hold it")
    }

    pub(crate) fn thread(&self, thread: &str) -> Result<ThreadView, Refusal> {
        self.engine.get(thread)?.ok_or_else(|| Refusal::not_found(thread))
    }

    /// The thread with its lifecycle state.
    pub(crate) fn state(&self, thread: &str) -> Result<ThreadState, Refusal> {
        self.engine.state(thread)?.ok_or_else(|| Refusal::not_found(thread))
    }

    /// Whether the thread's queue is held, and its items in the order they start.
    pub(crate) fn queue(&self, thread: &str) -> Result<(bool, Vec<QueueItem>), Refusal> {
        self.engine.queue(thread)?.ok_or_else(|| Refusal::not_found(thread))
    }

    /// The engine's decision on `command`, its events or its refusal.
    pub(crate) fn decide(&self, thread: &str, command: Command) -> Result<Vec<Event>, Refusal> {
        Ok(self.engine.decide(thread, command)??)
    }

    /// The `seq` a call that recorded `events` answers with: the last of them, or the thread's newest when it recorded none.
    pub(crate) fn seq_of(&self, thread: &str, events: &[Event]) -> Result<u64, Refusal> {
        match events.last() {
            Some(last) => Ok(last.seq),
            None => Ok(self.thread(thread)?.last_seq),
        }
    }

    /// A turn asked to stop ends when its CLI says so, a moment later: a turn started on the thread meanwhile waits for that end (a few seconds at most)
    /// instead of finding the thread busy.
    pub(crate) async fn await_stopped(&self, thread: &str) {
        if !self.in_flight.stopping(thread) {
            return;
        }
        let ending = || self.in_flight.stopping(thread) || self.engine.get(thread).ok().flatten().is_some_and(|view| Known::of(&view).running);
        let _ = waits::poll_until_async("the stopped turn ends", std::time::Duration::from_secs(5), || (!ending()).then_some(())).await;
    }

    /// Checks that a turn can run and takes the thread for it. The order of the refusals is the contract's: the driver, the workspace's executor,
    /// a turn already running.
    pub(crate) fn prepare(self: &Arc<Self>, thread: &str, known: &Known, turn: Option<String>, input: TurnInput) -> Result<Prepared, Refusal> {
        let Some(driver) = Driver::parse(&input.driver) else { return Err(Refusal::new(code::UNKNOWN_DRIVER, message::unknown_driver(&input.driver))) };
        let Some(channel) = self.executors.get(&input.workspace) else {
            return Err(Refusal::new(exec_proto::Code::NoExecutor.as_str(), format!("no executor is attached for workspace {}", input.workspace)));
        };
        let running = || Refusal::new(code::TURN_RUNNING, message::turn_running(thread));
        if known.running {
            return Err(running());
        }
        let turn = turn.unwrap_or_else(|| format!("turn-{}", self.engine.new_id()));
        let merge = self.engine.pending_merge(thread).unwrap_or(None);
        let request = TurnRequest {
            thread_id: thread.to_string(),
            run_id: turn.clone(),
            instance_id: driver.id().into(),
            model: input.model.clone().or_else(|| known.model.clone()),
            // A workspace that is a directory or a worktree of its executor is where the CLI runs; the root is the executor's own directory
            cwd: self.executors.place(&input.workspace).prefix.filter(|p| !p.is_empty()).unwrap_or_else(|| ".".into()),
            prompt: with_context(merge.as_ref(), &input.prompt),
            runtime_mode: input.runtime_mode.clone().unwrap_or_else(|| "full-access".into()),
            interaction_mode: input.interaction_mode.clone().unwrap_or_else(|| "default".into()),
            provider_events: input.provider_events,
            goal_objective: input.goal_objective,
            resume_goal: input.resume_goal,
            goal_control: input.goal_control,
            reasoning_effort: input.reasoning_effort,
            fast_mode: input.fast_mode,
            resume: self.engine.provider_session(thread, driver.id()).unwrap_or(None),
            // a live CLI is told of the tool server when its process starts
            tools: (driver == Driver::ClaudeAgent).then(|| ToolServer { url: self.mcp_url(thread), token: self.mcp_token(thread) }),
        };
        let claim = self.in_flight.claim(thread, &turn).ok_or_else(running)?;
        Ok(Prepared { runner: Arc::clone(self), thread: thread.to_string(), turn, driver, channel, workspace: input.workspace, claim, request, said: input.prompt, attachments: Vec::new(), checkpoint_alias_prefix: None, merge })
    }

    /// Asks the running turn of `thread` (the one `named`, when one is) to stop, and stops its CLI; the turn ends `interrupted`. None when there is none.
    pub(crate) fn interrupt(&self, thread: &str, named: Option<&str>) -> Option<String> {
        let turn = self.in_flight.interrupt(thread, named)?;
        self.stop_process(thread);
        Some(turn)
    }

    /// Stops what runs the thread's turn: the turn on its live session.
    pub(crate) fn stop_process(&self, thread: &str) {
        self.sessions.interrupt(thread);
    }

    /// The person's answer to an approval a live session asked for; whether the session was waiting for it.
    pub(crate) fn answer_session(&self, thread: &str, approval: &str, verdict: Verdict) -> bool {
        self.sessions.answer(thread, approval, verdict)
    }

    /// The person's answer to a question a live session asked (`None`: they closed it); whether the session was waiting for it.
    pub(crate) fn answer_input_session(&self, thread: &str, request: &str, answer: Option<String>) -> bool {
        self.sessions.answer_input(thread, request, answer)
    }

    /// The running turn goes on with `prompt`, which its live session takes as it is. The engine decides first, so a refusal changes nothing; a turn the group
    /// does not run is refused for want of one. A session that does not take the steer leaves an error in the turn's log and refuses the call.
    pub(crate) async fn steer(&self, input: &agent_api_agent::queue::SteerParams) -> Result<(String, Vec<Event>), Refusal> {
        let agent_api_agent::queue::SteerParams { thread, turn, prompt, item, client_message_id } = input;
        let thread = thread.as_str();
        let events = {
            let edits = self.edit_holds();
            if item.as_deref().is_some_and(|item| edits.holds(thread, item)) {
                return Err(Refusal::new(agent_api_agent::queue::code::ITEM_EDITING, "This queued message is being edited."));
            }
            self.decide(thread, Command::Steer { turn: turn.clone(), prompt: prompt.clone(), item: item.clone(), client_message_id: client_message_id.clone() })?
        };
        let said = events.first().and_then(|e| e.data.get("prompt")).and_then(|p| p.as_str()).unwrap_or_default().to_string();
        let running = self.in_flight.steer(thread, turn.as_deref()).ok_or_else(|| Refusal::new(code::NO_TURN, message::no_turn(thread, turn.as_deref())))?;
        if let Err(why) = self.sessions.steer(thread, &said).await {
            self.engine.record(thread, Some(&running), ThreadEvent::Error { code: crate::domain::neutral::CLI_ERROR.into(), message: why.clone() })?;
            return Err(Refusal::new(code::NO_TURN, why));
        }
        Ok((running, events))
    }

    /// Ends the thread's turn and its process now. A turn the group holds no process of cannot end by itself, so its finish is recorded here.
    pub(crate) fn force_stop(&self, thread: &str, turn: Option<String>) -> Result<Vec<Event>, Refusal> {
        let events = self.decide(thread, Command::ForceStop { turn })?;
        let stopped = events.first().and_then(|e| e.turn.clone());
        if self.interrupt(thread, stopped.as_deref()).is_none() {
            self.executors.unbind(thread);
            self.engine.record(thread, stopped.as_deref(), ThreadEvent::TurnFinished { reason: FinishReason::Interrupted, cause: None, provider_completion: None })?;
            self.release_requests(thread);
        }
        Ok(events)
    }

    /// The CLI's conversation of the thread is detached: the running turn does not keep the one it announced, and the permissions given for the
    /// session are no more.
    pub(crate) fn forget_session(&self, thread: &str) {
        self.sessions.forget(thread);
        self.in_flight.detach(thread);
        self.waiting.forget_grants(thread);
    }

    /// The thread's gateway token opens nothing any more.
    pub(crate) fn release_route(&self, thread: &str) {
        self.gateway.release(thread);
    }

    /// The thread's requests that wait are answered as unanswerable: its turn is over.
    pub(crate) fn release_requests(&self, thread: &str) {
        if !self.sessions.alive(thread) {
            self.mcp_tokens.lock().unwrap_or_else(|p| p.into_inner()).remove(thread);
        }
        self.release_route(thread);
        self.waiting.release(thread);
    }

    /// Runs the thread's queue again on a task of its own, for a turn that has just ended.
    pub(crate) fn start_next_later(&self, thread: &str) {
        let (runner, thread) = (self.arc(), thread.to_string());
        tokio::spawn(async move {
            runner.start_next(&thread).await;
        });
    }

    pub(crate) fn edit_holds(&self) -> std::sync::MutexGuard<'_, EditHolds> {
        let mut holds = self.edit_holds.lock().unwrap_or_else(|error| error.into_inner());
        holds.prune();
        holds
    }

    pub(crate) fn wake_queue_after(&self, thread: &str, wait: std::time::Duration) {
        let (runner, thread) = (self.me.clone(), thread.to_string());
        tokio::spawn(async move {
            waits::pace_async("the edit hold runs out", wait).await;
            if let Some(runner) = runner.upgrade() {
                drop(runner.edit_holds());
                runner.start_next(&thread).await;
            }
        });
    }

    /// After a restart settled the thread's turn as interrupted: starts the next queued prompt once the workspace's executor is back. The interrupted
    /// turn itself is never run again, it may have had side effects; a prompt sent after it resumes the kept session.
    fn resume_queue_later(&self, thread: &str) {
        let Ok(handle) = tokio::runtime::Handle::try_current() else {
            tracing::warn!(event = "agent_queue.resume_no_runtime", thread = %thread);
            return;
        };
        let (runner, thread) = (self.arc(), thread.to_string());
        handle.spawn(async move {
            let Some(item) = runner.engine.queue(&thread).ok().flatten().and_then(|(_, items)| items.into_iter().next()) else { return };
            let workspace = item.workspace.or_else(|| runner.thread(&thread).ok().and_then(|view| view.workspace)).unwrap_or_default();
            if waits::poll_until_async("the workspace's executor is back", RESTART_WINDOW, || runner.executors.get(&workspace).map(|_| ())).await.is_ok() {
                runner.start_next(&thread).await;
                return;
            }
            tracing::warn!(event = "agent_queue.resume_no_executor", thread = %thread, workspace = %workspace);
        });
    }

    /// The first prompt of the thread's queue, when the thread may start it by itself: it is active, its queue is not held and no turn runs.
    fn next_item(&self, thread: &str) -> Option<QueueItem> {
        let (held, items) = self.engine.queue(thread).ok().flatten()?;
        let state = self.engine.state(thread).ok().flatten()?;
        let free = state.archived_at_ms.is_none() && state.deleted_at_ms.is_none() && state.thread.status == Status::Idle && self.in_flight.running(thread).is_none();
        if held || !free {
            return None;
        }
        items.into_iter().next()
    }

    /// Starts the prompts of the thread's queue, one turn, whose id is the item's: the first that can run. A prompt that cannot run (its driver is
    /// unknown, its workspace has no executor) leaves the queue as a turn that failed, and the next is tried. The id of the first turn started.
    pub(crate) async fn start_next(self: &Arc<Self>, thread: &str) -> Option<String> {
        let mut first = None;
        while let Some(item) = self.next_item(thread) {
            match self.start_item(thread, &item.item).await {
                Started::Running(turn) => return first.or(Some(turn)),
                Started::Failed(turn) => {
                    first.get_or_insert(turn);
                }
                Started::Nothing => return first,
            }
        }
        first
    }

    async fn start_item(self: &Arc<Self>, thread: &str, item: &str) -> Started {
        let prepared = match self.prepare_queued(thread, item) {
            Ok(prepared) => prepared,
            Err(outcome) => return outcome,
        };
        match prepared.launch().await {
            Ok(turn) => Started::Running(turn),
            Err(refusal) => {
                tracing::warn!(event = "agent_queue.start_refused", thread = %thread, item = %item, reason = %refusal.message);
                Started::Nothing
            }
        }
    }

    fn prepare_queued(self: &Arc<Self>, thread: &str, wanted: &str) -> Result<Prepared, Started> {
        let edits = self.edit_holds();
        let item = self.next_item(thread).filter(|item| item.item == wanted).ok_or(Started::Nothing)?;
        if edits.holds(thread, wanted) {
            return Err(Started::Nothing);
        }
        let view = self.thread(thread).map_err(|_| Started::Nothing)?;
        let workspace = item.workspace.clone().or_else(|| view.workspace.clone()).unwrap_or_default();
        let driver = item.driver.clone().or_else(|| view.driver.clone()).unwrap_or_default();
        let input = TurnInput { workspace, driver, model: item.model.clone(), prompt: item.prompt.clone(), runtime_mode: item.runtime_mode.clone(), interaction_mode: item.interaction_mode.clone(), provider_events: false, goal_objective: None, resume_goal: false, goal_control: None, reasoning_effort: None, fast_mode: None };
        let prepared = match self.prepare(thread, &Known::of(&view), Some(item.item.clone()), input) {
            Ok(prepared) => prepared,
            Err(refusal) if refusal.code == code::TURN_RUNNING => return Err(Started::Nothing),
            Err(refusal) => {
                tracing::warn!(event = "agent_queue.start_refused", thread = %thread, item = %wanted, reason = %refusal.message);
                return Err(match self.fail_item(thread, &item, &refusal) {
                    Ok(()) => Started::Failed(item.item),
                    Err(_) => Started::Nothing,
                });
            }
        };
        self.decide(thread, Command::QueueStart { item: item.item.clone() }).map_err(|refusal| {
            tracing::warn!(event = "agent_queue.start_refused", thread = %thread, item = %wanted, reason = %refusal.message);
            Started::Nothing
        })?;
        Ok(prepared)
    }

    /// The prompt of `item` cannot run: it leaves the queue as a turn of its own id that began and failed with the reason.
    fn fail_item(&self, thread: &str, item: &QueueItem, why: &Refusal) -> Result<(), Refusal> {
        self.decide(thread, Command::QueueStart { item: item.item.clone() })?;
        let turn = Some(item.item.as_str());
        for event in [
            ThreadEvent::TurnStarted {},
            ThreadEvent::message_delta(Role::User, item.prompt.clone()),
            ThreadEvent::Error { code: why.code.clone(), message: why.message.clone() },
            ThreadEvent::TurnFinished { reason: FinishReason::Failed, cause: None, provider_completion: None },
        ] {
            self.engine.record(thread, turn, event)?;
        }
        Ok(())
    }

    /// Ends what a deleted thread runs.
    pub(crate) fn stop_for_delete(&self, thread: &str) {
        if self.interrupt(thread, None).is_some() {
            self.release_requests(thread);
        }
    }
}

/// How long a restarted service waits for the executor of a queued prompt to connect again (rca-exec's default reconnect window).
const RESTART_WINDOW: std::time::Duration = std::time::Duration::from_secs(15 * 60);

enum Started {
    Running(String),
    Failed(String),
    Nothing,
}
