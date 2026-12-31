//! One socket's RPC session as a state machine without I/O: the adapter feeds it each text message and polls it for live frames.
//! Scope checks come first, from the table in `t3-contracts`; an RPC this server does not build answers a declared failure.
use crate::application::access::guests::ShareWithGuest;
use crate::application::access::peers::{ListPeers, UnlinkPeer};
use crate::application::attachments::{CreateAssetUrl, CreateUploadUrl, DeleteAttachment, PersistChatAttachments};
use crate::application::core::{Core, Principal};
use crate::application::engine::{Failure, Published, Subscription, thread_event_frame};
use crate::application::failure::QueryFailure;
use crate::application::host::desktop_admin;
use crate::application::host::activity::ReportClientActivity;
use crate::application::host::desktop_admin::{Admin, RunDesktopAdmin};
use crate::application::host::machine::{FollowStorage, ReadHostResources, ScanAgentSessions};
use crate::application::mobile::preferences::{ReadViewPreferences, SetViewPreferences};
use crate::application::mobile::sessions::OpenSavedSession;
use crate::application::preview::tabs::{AdjustPreview, ClosePreview, FollowPreviews, ListPreviews, OpenPreview, ReportPreviewStatus, ResizePreview};
use crate::application::providers::catalog::{ReadServerConfig, RefreshProviders, UpdateProvider};
use crate::application::providers::settings::UpdateSettings;
use crate::application::providers::sign_in::{AnswerProviderSignIn, CancelProviderSignIn, CompleteProviderSignIn, FollowProviderSignIn, ReconnectChatGpt, SignOutProvider, StartProviderSignIn};
use crate::application::providers::usage::{ReadUsage, SpendResetCredit};
use crate::application::pull_requests::changes::{CommentOnPullRequest, EditComment, EditPullRequest, MarkFilesViewed, ReactToComment, RefreshPullRequests, ReplyToReviewThread, ReportPullRequestState, RequestReviewers, ResolveReviewThread, RunPullRequestAction, SetLabels, SubmitReview};
use crate::application::pull_requests::checkout::{PreparePullRequestThread, ReadDiffFile};
use crate::application::pull_requests::clones::{CancelClone, FollowClones, RetryClone, StartClone};
use crate::application::pull_requests::guide::{GenerateReviewGuide, ReadReviewGuide};
use crate::application::pull_requests::lists::{ListLinkedThreads, ListPullRequests, ReadFilterOptions, ReadListStats};
use crate::application::pull_requests::one::{ListLabelCandidates, ListReviewerCandidates, ReadActivity, ReadChangeBreakdown, ReadChecks, ReadPullRequest, ReadPullRequestPreview, ReadRouting, ReadRoutingIdentity, ReadStack, ReadSummary, ReadThreadComments, ReadViewedFiles};
use crate::application::pull_requests::source_control::{AwaitSignIn, CancelSignIn, DiscoverSourceControl, LookUpRepository, PublishRepository, ReadAppAccess, StartSignIn};
use crate::application::schedules::{DeleteSchedule, EnableSchedule, FollowSchedules, ListWebhookDeliveries, ReadWebhookDelivery, RotateWebhookToken, RunSchedule, SaveSchedule};
use crate::application::terminal::{ActOnTerminal, CloseTerminal, FollowTerminal, FollowTerminals, OpenTerminal};
use crate::application::threads::desktop;
use crate::application::threads::desktop::{Desk, ReadDesktopThreads};
use crate::application::threads::launch::{LaunchFailure, LaunchThread};
use crate::application::threads::reads::{ListArchivedThreads, ListOlderThreads, ReadChildWork, ReadCommandOutput, ReadFamily, ReadThreadLinks, ReadThreadTitles, ReadTurnItem, ReadWorkflowScript, SearchThreads, SuggestPrompt};
use crate::application::threads::runs::{AnswerSecret, DispatchCommand, ForceStopRun, StopWorkflow};
use crate::application::threads::snapshots::{FollowShell, FollowThread, ReadProjection};
use crate::application::threads::triage::PrepareTriage;
use crate::application::workspace::desktop_vcs;
use crate::application::workspace::desktop_vcs::RunDesktopVcs;
use crate::application::workspace::files::{BrowseFolder, ListFiles, ReadFile, ReadFileMetadata, SearchFiles, WriteFile};
use crate::application::workspace::projects::{CreateProject, CreateProjectFromThread, OpenScratchProject};
use crate::application::workspace::review::{ReadReviewDiff, ReadReviewFile};
use crate::application::workspace::stacked::RunStackedAction;
use crate::application::workspace::vcs::{CreateRef, FollowBranch, FollowStatus, InitRepository, ListRefs, PullBranch, RefreshBranch, RefreshStatus, SwitchRef};
use crate::application::workspace::worktrees::{CancelSetup, CreateWorktree, FollowSetup, ListWorktreeThreads, ReadThreadDiff};
use crate::domain::command::Family;
use crate::infrastructure::service::Service;
use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use t3_contracts::wire;
use t3_contracts::rpc::{FromClient, StreamPacer, self};
use t3_contracts::scopes::required_scopes;

/// Stops a background follower when the RPC stream that owns it closes.
struct StopFollow(Arc<AtomicBool>);

impl Drop for StopFollow {
    fn drop(&mut self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

enum Kind {
    Shell,
    Thread { id: String, _stop: StopFollow },
    Idle,
    /// The pull request refresh stream, with the last epoch it has reached (a new follower starts at the current one: the recorded host sends it no replay).
    Refreshes(u64),
    Followed { _stop: StopFollow },
}

struct Stream {
    id: Value,
    kind: Kind,
    floor: u64,
    pacer: StreamPacer,
    /// The follower said the stream is over: it ends when the pacer has sent and been acked everything.
    ending: bool,
}

pub struct Connection {
    svc: Core,
    principal: Principal,
    live: Subscription,
    streams: Vec<Stream>,
    fibers: u64,
    /// The snapshots the threads following worktree setups send, with the id of the stream each is for.
    setups: Receiver<(Value, Value)>,
    setup_tx: Sender<(Value, Value)>,
}

fn command_span(tag: &str, payload: &Value) -> Option<tracing::Span> {
    let kind = payload.get("command").filter(|v| v.is_object()).unwrap_or(payload).get("type").and_then(Value::as_str).unwrap_or("");
    let (family, known) = match tag {
        "projects.mutate" => ("mutation", crate::application::workspace::projects::FORWARDED.contains(&kind)),
        "orchestration.dispatchCommand" => {
            static TYPES: std::sync::OnceLock<Vec<&str>> = std::sync::OnceLock::new();
            ("command", TYPES.get_or_init(t3_contracts::rows::command_types).contains(&kind))
        }
        _ => return None,
    };
    let name = if known { kind } else { "unknown" };
    Some(tracing::info_span!("t3.command", otel.name = %format!("t3.{family}.{name}"), api.outcome = tracing::field::Empty))
}

/// Feeds a stream, named by its request, from another thread until the flag is set.
type Follow<T> = fn(&Core, T, Value, Sender<(Value, Value)>, Arc<AtomicBool>);

fn after(payload: &Value) -> Option<u64> {
    payload.get("afterSequence").and_then(Value::as_u64)
}

/// The first frames of a stream, with the mark that they are complete when the caller asked for one.
fn synchronized(payload: &Value, mut frames: Vec<Value>) -> Vec<Value> {
    if payload.get("requestCompletionMarker").and_then(Value::as_bool).unwrap_or(false) {
        frames.push(json!({"kind": "synchronized"}));
    }
    frames
}

impl Connection {
    pub fn new(service: &Service, principal: Principal) -> Connection {
        let svc = service.0.clone();
        let (tx, live) = channel();
        svc.engine().register(tx);
        let (setup_tx, setups) = channel();
        Connection { svc, principal, live, streams: Vec::new(), fibers: 0, setups, setup_tx }
    }

    /// The frames to send for one inbound text message.
    pub fn on_message(&mut self, text: &str) -> Vec<String> {
        let mut out = Vec::new();
        match rpc::parse_client_message(text) {
            Err(e) => tracing::info_span!("t3.protocol.invalid", api.outcome = "invalid").in_scope(|| out.push(rpc::protocol_error(&e.0))),
            Ok(frames) => {
                for frame in frames {
                    match frame {
                        FromClient::Ping => tracing::info_span!("t3.protocol.ping", api.outcome = "ok").in_scope(|| out.push(rpc::pong())),
                        FromClient::Ack { request_id } => {
                            let _span = tracing::info_span!("t3.protocol.ack", api.outcome = "ok").entered();
                            if let Some(s) = self.streams.iter_mut().find(|s| s.id == request_id) {
                                s.pacer.ack();
                            }
                        }
                        FromClient::Interrupt { request_id } => {
                            let _span = tracing::info_span!("t3.protocol.interrupt", api.outcome = "ok").entered();
                            if self.streams.iter().any(|s| s.id == request_id) {
                                self.streams.retain(|s| s.id != request_id);
                                self.fibers += 1;
                                out.push(rpc::exit_interrupted(&request_id, self.fibers));
                            }
                        }
                        FromClient::Eof => tracing::info_span!("t3.protocol.eof", api.outcome = "ok").in_scope(|| ()),
                        FromClient::Request { id, tag, payload } => out.extend(self.request(id, &tag, &payload)),
                    }
                }
            }
        }
        out.extend(self.flush());
        out.iter().map(Value::to_string).collect()
    }

    /// Live events that arrived since the last call, as the chunks their streams may send now.
    pub fn poll(&mut self) -> Vec<String> {
        let pending: Vec<Arc<Published>> = self.live.try_iter().collect();
        for published in pending {
            let seq = published.event.sequence;
            for s in self.streams.iter_mut().filter(|s| seq > s.floor) {
                match &s.kind {
                    Kind::Shell => published.shell.iter().for_each(|f| s.pacer.push(f.clone())),
                    Kind::Thread { id, .. } if published.event.thread_id.as_deref() == Some(id) => s.pacer.push(thread_event_frame(&published.event)),
                    _ => {}
                }
                s.floor = seq;
            }
        }
        let epoch = self.svc.pr_refresh_epoch();
        for s in self.streams.iter_mut() {
            if let Kind::Refreshes(seen) = &mut s.kind {
                if epoch > *seen {
                    *seen = epoch;
                    s.pacer.push(json!(epoch));
                }
            }
        }
        let snapshots: Vec<(Value, Value)> = self.setups.try_iter().collect();
        for (id, snapshot) in snapshots {
            if let Some(stream) = self.streams.iter_mut().find(|s| s.id == id && matches!(s.kind, Kind::Followed { .. })) {
                if snapshot == rpc::end_marker() {
                    stream.ending = true;
                } else {
                    stream.pacer.push(snapshot);
                }
            }
        }
        self.flush().iter().map(Value::to_string).collect()
    }

    fn flush(&mut self) -> Vec<Value> {
        let mut out = Vec::new();
        for s in &mut self.streams {
            match s.pacer.next_chunk() {
                Some(values) => out.push(rpc::chunk(&s.id, values)),
                None if s.ending && s.pacer.drained() => {
                    out.push(rpc::exit_success(&s.id, Some(Value::Null)));
                    s.id = Value::Null;
                }
                None => {}
            }
        }
        self.streams.retain(|s| !s.id.is_null());
        out
    }

    fn open(&mut self, id: Value, kind: Kind, floor: u64, first: Vec<Value>) {
        let mut pacer = StreamPacer::default();
        first.into_iter().for_each(|v| pacer.push(v));
        self.streams.retain(|s| s.id != id);
        self.streams.push(Stream { id, kind, floor, pacer, ending: false });
    }

    fn request(&mut self, id: Value, tag: &str, payload: &Value) -> Vec<Value> {
        let scopes = if tag == "server.refreshProviders" && t3_contracts::payload::workspace_provider_refresh(payload).is_some() {
            required_scopes("orchestration.getThreadProjection")
        } else {
            required_scopes(tag)
        };
        let method = if scopes.is_some() { tag } else { "unknown" };
        let span = tracing::info_span!("t3.rpc", otel.name = %format!("t3.rpc.{method}"), api.outcome = tracing::field::Empty).entered();
        let child = if span.is_disabled() { None } else { command_span(tag, payload).map(tracing::Span::entered) };
        let frames = self.dispatch_request(id, tag, payload, scopes);
        let outcome = if frames.iter().any(|frame| frame.pointer("/exit/_tag").and_then(Value::as_str) == Some("Failure")) { "refused" } else { "ok" };
        span.record("api.outcome", outcome);
        if let Some(child) = child { child.record("api.outcome", outcome); }
        frames
    }

    /// Why a request is refused before it is read: an unknown tag, a scope the caller lacks or a payload that does not decode.
    fn barred(&self, id: &Value, tag: &str, payload: &Value, scopes: Option<&[&str]>) -> Option<Value> {
        let Some(needed) = scopes else {
            self.svc.log("rpc.unsupported", &[("tag", tag.to_string()), ("known", "false".into())]);
            return Some(rpc::exit_defect(id, &format!("Unknown request tag: {tag}")));
        };
        if let Some(missing) = needed.iter().find(|n| !self.principal.scopes.iter().any(|s| s == *n)) {
            self.svc.log("rpc.denied", &[("tag", tag.to_string()), ("scope", missing.to_string()), ("tokenId", self.principal.token_id.clone())]);
            return Some(rpc::exit_failure(id, wire::authorization_error(missing)));
        }
        let message = t3_contracts::payload::defect(tag, payload)?;
        self.svc.log("rpc.payload.undecodable", &[("tag", tag.to_string())]);
        Some(rpc::exit_defect(id, &message))
    }

    /// Opens a stream that is given only its first frames.
    fn idle(&mut self, id: Value, tag: &str, frames: Result<Vec<Value>, QueryFailure>) -> Vec<Value> {
        match frames {
            Ok(frames) => {
                self.open(id, Kind::Idle, 0, frames);
                vec![]
            }
            Err(failure) => vec![self.answered(&id, tag, Err(failure))],
        }
    }

    /// Opens a stream that `follow` feeds from another thread until it is closed.
    fn followed<T>(&mut self, id: Value, tag: &str, opened: Result<(T, Value), QueryFailure>, follow: Follow<T>) -> Vec<Value> {
        match opened {
            Ok((fold, first)) => {
                let stop = Arc::new(AtomicBool::new(false));
                follow(&self.svc, fold, id.clone(), self.setup_tx.clone(), stop.clone());
                self.open(id, Kind::Followed { _stop: StopFollow(stop) }, 0, vec![first]);
                vec![]
            }
            Err(failure) => vec![self.answered(&id, tag, Err(failure))],
        }
    }

    fn follow_thread(&mut self, id: Value, payload: &Value) -> Vec<Value> {
        let Some(thread) = payload.get("threadId").and_then(Value::as_str) else {
            return vec![rpc::exit_failure(&id, wire::not_found_error("thread", ""))];
        };
        match self.svc.run(FollowThread { thread, after: after(payload) }) {
            Ok((frames, floor)) => {
                let stop = Arc::new(AtomicBool::new(false));
                self.svc.start_thread_event_follow(thread, stop.clone());
                self.open(id, Kind::Thread { id: thread.to_string(), _stop: StopFollow(stop) }, floor, synchronized(payload, frames));
                vec![]
            }
            Err(_) => vec![rpc::exit_failure(&id, wire::thread_projection_error(thread))],
        }
    }

    fn follow_setup(&mut self, id: Value, payload: &Value) -> Vec<Value> {
        let Some(thread) = payload.get("threadId").and_then(Value::as_str) else { return vec![rpc::exit_failure(&id, wire::not_found_error("thread", ""))] };
        match self.svc.answer(FollowSetup(thread)) {
            Some((fold, first)) => {
                let stop = Arc::new(AtomicBool::new(false));
                if !fold.finished() {
                    self.svc.follow_setup(thread, fold, id.clone(), self.setup_tx.clone(), stop.clone());
                }
                self.open(id, Kind::Followed { _stop: StopFollow(stop) }, 0, vec![first]);
            }
            None => self.open(id, Kind::Idle, 0, vec![Value::Null]),
        }
        vec![]
    }

    fn terminal_stream(&mut self, id: Value, tag: &str, payload: &Value) -> Vec<Value> {
        match self.svc.run(FollowTerminal { payload, attach: tag == "terminal.attach" }) {
            Ok((follow, first)) => {
                let stop = Arc::new(AtomicBool::new(false));
                if !follow.ended() {
                    self.svc.follow_terminal(follow, id.clone(), self.setup_tx.clone(), stop.clone());
                }
                self.open(id, Kind::Followed { _stop: StopFollow(stop) }, 0, first);
                vec![]
            }
            Err(failure) => vec![self.answered(&id, tag, Err(failure))],
        }
    }

    fn command(&self, id: Value, tag: &str, payload: &Value) -> Vec<Value> {
        let command = payload.get("command").filter(|c| c.is_object()).unwrap_or(payload);
        let project = tag == "projects.mutate";
        let kind = command.get("type").and_then(Value::as_str).unwrap_or("");
        if let Some(Err(message)) = command.as_object().filter(|_| !project).and_then(|body| t3_contracts::payload::command_decoded(kind, body)) {
            self.svc.log("rpc.command.undecodable", &[("tag", tag.to_string())]);
            return vec![rpc::exit_defect(&id, &message)];
        }
        match self.svc.run(DispatchCommand { family: if project { Family::Project } else { Family::Thread }, raw: command }) {
            Ok(done) => vec![rpc::exit_success(&id, Some(done.row.unwrap_or_else(|| json!({"sequence": done.sequence}))))],
            Err(Failure::Defect(message)) => {
                self.svc.log("rpc.command.undecodable", &[("tag", tag.to_string())]);
                vec![rpc::exit_defect(&id, &message)]
            }
            Err(Failure::Refused { command_id, command_type, message }) => {
                self.svc.log("rpc.command.refused", &[("type", command_type.clone()), ("message", message.clone())]);
                let missing = message.strip_prefix("project ").and_then(|m| m.strip_suffix(" does not exist"));
                let error = match (project, missing) {
                    (true, Some(missing)) => wire::project_not_found_error(&command_id, missing),
                    (true, None) => wire::project_mutation_error(&command_id, wire::PROJECT_MUTATION_FAILED),
                    (false, _) => wire::dispatch_error(&command_id, &command_type, &message),
                };
                vec![rpc::exit_failure(&id, error)]
            }
            Err(Failure::ThreadMissing { command_id, command_type, thread_id }) => {
                self.svc.log("rpc.command.refused", &[("type", command_type.clone()), ("message", wire::projection_load_failed(&thread_id))]);
                vec![rpc::exit_failure(&id, if project { wire::project_mutation_error(&command_id, wire::PROJECT_MUTATION_FAILED) } else { wire::dispatch_thread_missing(&command_id, &command_type, &thread_id) })]
            }
            Err(Failure::PreviouslyRejected { command_id, command_type, reason }) => {
                self.svc.log("rpc.command.refused", &[("type", command_type.clone()), ("message", reason.clone())]);
                vec![rpc::exit_failure(&id, if project { wire::project_mutation_error(&command_id, wire::PROJECT_MUTATION_FAILED) } else { wire::dispatch_previously_rejected(&command_id, &command_type, &reason) })]
            }
            Err(Failure::ProjectNotEmpty { command_id, project_id }) => {
                self.svc.log("rpc.command.refused", &[("type", "project.delete".into()), ("message", wire::project_not_empty(&project_id))]);
                vec![rpc::exit_failure(&id, wire::project_not_empty_error(&command_id, &project_id))]
            }
        }
    }

    fn dispatch_request(&mut self, id: Value, tag: &str, payload: &Value, scopes: Option<&[&str]>) -> Vec<Value> {
        if let Some(refusal) = self.barred(&id, tag, payload, scopes) {
            return vec![refusal];
        }
        match tag {
            "server.probe" => vec![rpc::exit_success(&id, Some(json!({})))],
            "server.getConfig" => vec![rpc::exit_success(&id, Some(self.svc.answer(ReadServerConfig)))],
            "subscribeServerConfig" => {
                self.open(id, Kind::Idle, 0, vec![json!({"version": 1, "type": "snapshot", "config": self.svc.answer(ReadServerConfig)})]);
                vec![]
            }
            "subscribeServerLifecycle" => {
                let env = self.svc.env();
                let cwd = env.cwd.clone();
                let project_name = cwd.rsplit('/').find(|p| !p.is_empty()).unwrap_or("").to_string();
                let frames = vec![
                    json!({"version": 1, "sequence": 1, "type": "welcome", "payload": {"environment": self.svc.descriptor(), "cwd": cwd, "projectName": project_name}}),
                    json!({"version": 1, "sequence": 2, "type": "ready", "payload": {"at": t3_contracts::time::iso(self.svc.now_ms()), "environment": self.svc.descriptor()}}),
                ];
                self.open(id, Kind::Idle, 0, frames);
                vec![]
            }
            "orchestration.subscribeShell" => match self.svc.run(FollowShell { after: after(payload) }) {
                Ok((frames, floor)) => {
                    self.open(id, Kind::Shell, floor, synchronized(payload, frames));
                    vec![]
                }
                Err(m) => vec![rpc::exit_defect(&id, &m)],
            },
            "orchestration.subscribeThread" => self.follow_thread(id, payload),
            "orchestration.getThreadProjection" => {
                let thread = payload.get("threadId").and_then(Value::as_str).unwrap_or("");
                match self.svc.answer(ReadProjection(thread)) {
                    Some(p) => vec![rpc::exit_success(&id, Some(p))],
                    None => vec![rpc::exit_failure(&id, wire::thread_projection_error(thread))],
                }
            }
            "orchestration.dispatchCommand" | "projects.mutate" => self.command(id, tag, payload),
            "orchestration.launchThread" => match self.svc.run(LaunchThread(payload)) {
                Ok(result) => vec![rpc::exit_success(&id, Some(result))],
                Err(LaunchFailure::Defect(message)) => {
                    self.svc.log("rpc.command.undecodable", &[("tag", tag.to_string())]);
                    vec![rpc::exit_defect(&id, &message)]
                }
                Err(LaunchFailure::Refused(error)) => vec![rpc::exit_failure(&id, error)],
            },
            "orchestration.getTurnItem" | "orchestration.searchThreads" | "orchestration.getThreadFamily" | "orchestration.getThreadTitles" | "orchestration.getNativeChildWork" | "orchestration.getThreadLinkMetadata" | "orchestration.getOlderSettledThreads" | "orchestration.forceStopThread" | "orchestration.getWorkflowScript" => {
                let answer = match tag {
                    "orchestration.getTurnItem" => self.svc.run(ReadTurnItem(payload)),
                    "orchestration.searchThreads" => self.svc.run(SearchThreads(payload)),
                    "orchestration.getThreadFamily" => self.svc.run(ReadFamily(payload)),
                    "orchestration.getThreadTitles" => self.svc.run(ReadThreadTitles(payload)),
                    "orchestration.getNativeChildWork" => self.svc.run(ReadChildWork(payload)),
                    "orchestration.getThreadLinkMetadata" => self.svc.run(ReadThreadLinks(payload)),
                    "orchestration.getOlderSettledThreads" => self.svc.run(ListOlderThreads(payload)),
                    "orchestration.forceStopThread" => self.svc.run(ForceStopRun(payload)),
                    _ => self.svc.run(ReadWorkflowScript(payload)),
                };
                vec![self.answered(&id, tag, answer.map(Some))]
            }
            "orchestration.getArchivedShellSnapshot" => vec![rpc::exit_success(&id, Some(self.svc.answer(ListArchivedThreads)))],
            "orchestration.stopWorkflow" => vec![self.answered(&id, tag, self.svc.run(StopWorkflow(payload)).map(|()| None))],
            "server.reportClientActivity" => vec![self.answered(&id, tag, self.svc.run(ReportClientActivity(payload)).map(|()| None))],
            "peerLinks.list" => vec![rpc::exit_success(&id, Some(self.svc.answer(ListPeers)))],
            "peerLinks.unlink" => vec![self.answered(&id, tag, self.svc.run(UnlinkPeer(payload)).map(Some))],
            "peerLinks.link" => vec![self.answered(&id, tag, Err(self.svc.peer_links_link(payload)))],
            "peerLinks.answerRequest" => vec![self.answered(&id, tag, Err(self.svc.peer_links_answer(payload)))],
            "guestShare.create" => vec![self.answered(&id, tag, self.svc.run(ShareWithGuest(payload)).map(Some))],
            "secrets.answerRequest" => vec![self.answered(&id, tag, self.svc.run(AnswerSecret(payload)).map(|()| None))],
            "orchestration.subscribePromptSuggestion" => self.idle(id, tag, self.svc.run(SuggestPrompt(payload))),
            "orchestration.subscribeCommandOutput" => self.idle(id, tag, self.svc.run(ReadCommandOutput(payload))),
            "projects.ensureScratch" | "projects.createNew" | "projects.createFromThread" => {
                let answer = match tag {
                    "projects.ensureScratch" => self.svc.run(OpenScratchProject),
                    "projects.createNew" => self.svc.run(CreateProject(payload)),
                    _ => self.svc.run(CreateProjectFromThread(payload)),
                };
                vec![self.answered(&id, tag, answer.map(Some))]
            }
            "projects.listEntries" | "projects.readFile" => {
                let answer = match tag {
                    "projects.listEntries" => self.svc.run(ListFiles(payload)),
                    _ => self.svc.run(ReadFile(payload)),
                };
                vec![match answer {
                    Ok(result) => rpc::exit_success(&id, Some(result)),
                    Err(error) => rpc::exit_failure(&id, error),
                }]
            }
            "projects.writeFile" | "filesystem.browse" | "filesystem.getMetadata" | "projects.searchEntries" | "orchestration.getTurnDiff" | "orchestration.getFullThreadDiff" | "vcs.createWorktree" | "worktreeSetup.cancel" => {
                let answer = match tag {
                    "projects.writeFile" => self.svc.run(WriteFile(payload)),
                    "filesystem.browse" => self.svc.run(BrowseFolder(payload)),
                    "filesystem.getMetadata" => self.svc.run(ReadFileMetadata(payload)),
                    "projects.searchEntries" => self.svc.run(SearchFiles(payload)),
                    "orchestration.getTurnDiff" => self.svc.run(ReadThreadDiff { payload, whole: false }),
                    "orchestration.getFullThreadDiff" => self.svc.run(ReadThreadDiff { payload, whole: true }),
                    "vcs.createWorktree" => self.svc.run(CreateWorktree(payload)),
                    _ => self.svc.run(CancelSetup(payload)),
                };
                vec![self.answered(&id, tag, answer.map(Some))]
            }
            "subscribeWorktreeSetup" => self.follow_setup(id, payload),
            "terminal.open" | "terminal.write" | "terminal.resize" | "terminal.clear" | "terminal.close" => {
                let answer = match tag {
                    "terminal.open" => self.svc.run(OpenTerminal(payload)).map(Some),
                    "terminal.close" => self.svc.run(CloseTerminal(payload)).map(|()| None),
                    _ => self.svc.run(ActOnTerminal { tag, payload }).map(|()| None),
                };
                vec![self.answered(&id, tag, answer)]
            }
            "terminal.attach" | "terminal.observe" => self.terminal_stream(id, tag, payload),
            "vcs.refreshStatus" | "vcs.listRefs" | "vcs.switchRef" | "vcs.createRef" | "vcs.pull" | "review.getDiffPreview" | "review.getDiffFileContents" => {
                let answer = match tag {
                    "vcs.refreshStatus" => self.svc.run(RefreshStatus(payload)),
                    "vcs.listRefs" => self.svc.run(ListRefs(payload)),
                    "vcs.switchRef" => self.svc.run(SwitchRef(payload)),
                    "vcs.createRef" => self.svc.run(CreateRef(payload)),
                    "vcs.pull" => self.svc.run(PullBranch(payload)),
                    "review.getDiffPreview" => self.svc.run(ReadReviewDiff(payload)),
                    _ => self.svc.run(ReadReviewFile(payload)),
                };
                vec![self.answered(&id, tag, answer.map(Some))]
            }
            "vcs.init" => vec![self.answered(&id, tag, self.svc.run(InitRepository(payload)).map(|()| Some(Value::Null)))],
            "vcs.refreshBranch" => vec![self.answered(&id, tag, self.svc.run(RefreshBranch(payload)).map(|()| Some(Value::Null)))],
            "subscribeVcsBranch" => self.followed(id, tag, self.svc.run(FollowBranch(payload)), Core::follow_vcs_status),
            "subscribeVcsStatus" => self.followed(id, tag, self.svc.run(FollowStatus(payload)), Core::follow_vcs_status),
            "git.runStackedAction" => {
                let stop = Arc::new(AtomicBool::new(false));
                match self.svc.run(RunStackedAction { payload, id: id.clone(), to: self.setup_tx.clone(), stop: stop.clone() }) {
                    Ok(()) => {
                        self.open(id, Kind::Followed { _stop: StopFollow(stop) }, 0, vec![]);
                        vec![]
                    }
                    Err(failure) => vec![self.answered(&id, tag, Err(failure))],
                }
            }
            "subscribeTerminalMetadata" => self.followed(id, tag, self.svc.run(FollowTerminals), Core::follow_terminal_metadata),
            "provider.auth.start" | "provider.auth.respond" | "provider.auth.complete" | "provider.auth.cancel" | "provider.auth.logout" | "provider.chatgpt.reconnect-profile" | "provider.chatgpt.import-profile" | "provider.consumeResetCredit" | "server.refreshProviders" | "server.updateProvider" | "server.updateSettings" | "server.getUsageSummary" | "server.refreshUsageRates" | "server.getHostResources" | "server.prepareTriage" => {
                let answer = match tag {
                    "provider.auth.start" => self.svc.run(StartProviderSignIn(payload)),
                    "provider.auth.respond" => self.svc.run(AnswerProviderSignIn(payload)),
                    "provider.auth.complete" => self.svc.run(CompleteProviderSignIn(payload)),
                    "provider.auth.cancel" => self.svc.run(CancelProviderSignIn(payload)),
                    "provider.auth.logout" => self.svc.run(SignOutProvider(payload)),
                    "provider.chatgpt.reconnect-profile" => self.svc.run(ReconnectChatGpt(payload)),
                    "provider.chatgpt.import-profile" => Err(self.svc.chatgpt_refused(payload, "import-profile")),
                    "provider.consumeResetCredit" => self.svc.run(SpendResetCredit(payload)),
                    "server.refreshProviders" => self.svc.run(RefreshProviders(payload)),
                    "server.updateProvider" => self.svc.run(UpdateProvider(payload)),
                    "server.updateSettings" => self.svc.run(UpdateSettings(payload)),
                    "server.getUsageSummary" => self.svc.run(ReadUsage(payload)),
                    "server.refreshUsageRates" => Ok(self.svc.refresh_usage_rates()),
                    "server.prepareTriage" => self.svc.run(PrepareTriage(payload)),
                    _ => self.svc.run(ReadHostResources),
                };
                vec![self.answered(&id, tag, answer.map(Some))]
            }
            "provider.chatgpt.handoff.subscribe" => vec![self.answered(&id, tag, Err(self.svc.chatgpt_refused(payload, "handoff")))],
            "mobile.session.openTab" => vec![self.answered(&id, tag, self.svc.run(OpenSavedSession(payload)).map(Some))],
            "mobile.viewPreferences.get" | "mobile.viewPreferences.set" => {
                let answer = match tag {
                    "mobile.viewPreferences.get" => self.svc.run(ReadViewPreferences),
                    _ => self.svc.run(SetViewPreferences(payload)),
                };
                vec![self.answered(&id, tag, answer.map(Some))]
            }
            "provider.auth.subscribe" => self.followed(id, tag, self.svc.run(FollowProviderSignIn(payload)), Core::follow_auth),
            "pullRequests.list" | "pullRequests.listStats" | "pullRequests.filterOptions" | "pullRequests.summary" | "pullRequests.preview" | "pullRequests.routing" | "pullRequests.routingIdentity" | "pullRequests.detail" | "pullRequests.checks" | "pullRequests.activity" | "pullRequests.threadComments" | "pullRequests.changeBreakdown" | "pullRequests.labelCandidates" | "pullRequests.reviewerCandidates" | "pullRequests.filesViewed" | "pullRequests.linkedThreads" | "sourceControl.lookupRepository" | "sourceControl.publishRepository" | "sourceControl.appAccess" | "sourceControl.signInStart" | "sourceControl.signInWait" | "projectClone.start" | "projectClone.cancel" | "projectClone.retry" => {
                let answer = match tag {
                    "pullRequests.list" => self.svc.run(ListPullRequests(payload)),
                    "pullRequests.listStats" => self.svc.run(ReadListStats(payload)),
                    "pullRequests.filterOptions" => self.svc.run(ReadFilterOptions(payload)),
                    "pullRequests.summary" => self.svc.run(ReadSummary(payload)),
                    "pullRequests.preview" => self.svc.run(ReadPullRequestPreview(payload)),
                    "pullRequests.routing" => self.svc.run(ReadRouting(payload)),
                    "pullRequests.routingIdentity" => self.svc.run(ReadRoutingIdentity(payload)),
                    "pullRequests.detail" => self.svc.run(ReadPullRequest(payload)),
                    "pullRequests.checks" => self.svc.run(ReadChecks(payload)),
                    "pullRequests.activity" => self.svc.run(ReadActivity(payload)),
                    "pullRequests.threadComments" => self.svc.run(ReadThreadComments(payload)),
                    "pullRequests.changeBreakdown" => self.svc.run(ReadChangeBreakdown(payload)),
                    "pullRequests.labelCandidates" => self.svc.run(ListLabelCandidates(payload)),
                    "pullRequests.reviewerCandidates" => self.svc.run(ListReviewerCandidates(payload)),
                    "pullRequests.filesViewed" => self.svc.run(ReadViewedFiles(payload)),
                    "pullRequests.linkedThreads" => self.svc.run(ListLinkedThreads(payload)),
                    "sourceControl.lookupRepository" => self.svc.run(LookUpRepository(payload)),
                    "sourceControl.publishRepository" => self.svc.run(PublishRepository(payload)),
                    "sourceControl.appAccess" => self.svc.run(ReadAppAccess(payload)),
                    "sourceControl.signInStart" => self.svc.run(StartSignIn(payload)),
                    "sourceControl.signInWait" => self.svc.run(AwaitSignIn(payload)),
                    "projectClone.start" => self.svc.run(StartClone(payload)),
                    "projectClone.cancel" => self.svc.run(CancelClone(payload)),
                    _ => self.svc.run(RetryClone(payload)),
                };
                vec![self.answered(&id, tag, answer.map(Some))]
            }
            "pullRequests.comment" | "pullRequests.updateComment" | "pullRequests.replyToThread" | "pullRequests.setThreadResolution" | "pullRequests.setReaction" | "pullRequests.requestReviewers" | "pullRequests.setLabels" | "pullRequests.submitReview" | "pullRequests.update" | "pullRequests.runAction" | "pullRequests.setFilesViewed" | "sourceControl.signInCancel" | "pullRequests.reportState" => {
                let answer = match tag {
                    "pullRequests.comment" => self.svc.run(CommentOnPullRequest(payload)),
                    "pullRequests.updateComment" => self.svc.run(EditComment(payload)),
                    "pullRequests.replyToThread" => self.svc.run(ReplyToReviewThread(payload)),
                    "pullRequests.setThreadResolution" => self.svc.run(ResolveReviewThread(payload)),
                    "pullRequests.setReaction" => self.svc.run(ReactToComment(payload)),
                    "pullRequests.requestReviewers" => self.svc.run(RequestReviewers(payload)),
                    "pullRequests.setLabels" => self.svc.run(SetLabels(payload)),
                    "pullRequests.submitReview" => self.svc.run(SubmitReview(payload)),
                    "pullRequests.update" => self.svc.run(EditPullRequest(payload)),
                    "pullRequests.runAction" => self.svc.run(RunPullRequestAction(payload)),
                    "pullRequests.setFilesViewed" => self.svc.run(MarkFilesViewed(payload)),
                    "sourceControl.signInCancel" => self.svc.run(CancelSignIn(payload)),
                    _ => self.svc.run(ReportPullRequestState(payload)),
                };
                vec![self.answered(&id, tag, answer.map(|()| None))]
            }
            "pullRequests.invalidate" => {
                self.svc.answer(RefreshPullRequests(payload));
                vec![rpc::exit_success(&id, Some(Value::Null))]
            }
            "pullRequests.stack" => vec![self.answered(&id, tag, self.svc.run(ReadStack(payload)).map(Some))],
            "pullRequests.reviewGuide" => vec![self.answered(&id, tag, self.svc.run(ReadReviewGuide(payload)).map(Some))],
            "pullRequests.generateReviewGuide" => vec![self.answered(&id, tag, self.svc.run(GenerateReviewGuide(payload)).map(Some))],
            "pullRequests.diffFileContents" => vec![self.answered(&id, tag, self.svc.run(ReadDiffFile(payload)).map(Some))],
            "git.preparePullRequestThread" => vec![self.answered(&id, tag, self.svc.run(PreparePullRequestThread(payload)).map(Some))],
            "server.discoverSourceControl" => vec![rpc::exit_success(&id, Some(self.svc.answer(DiscoverSourceControl)))],
            "pullRequests.subscribeRefreshes" => {
                let epoch = self.svc.pr_refresh_epoch();
                self.open(id, Kind::Refreshes(epoch), 0, vec![]);
                vec![]
            }
            "server.getStorageCleanupReport" => {
                self.open(id, Kind::Idle, 0, self.svc.storage_cleanup_stream());
                vec![]
            }
            "agentSessions.scan" => vec![rpc::exit_success(&id, Some(self.svc.answer(ScanAgentSessions)))],
            "cloud.getRelayClientStatus" => vec![rpc::exit_success(&id, Some(self.svc.relay_client_status()))],
            "server.runStorageCleanup" => vec![rpc::exit_success(&id, Some(self.svc.run_storage_cleanup()))],
            "server.signalProcess" => vec![rpc::exit_success(&id, Some(self.svc.signal_process(payload)))],
            "device.close" | "preview.clearProfile" | "preview.reportProfiles" => vec![rpc::exit_success(&id, Some(Value::Null))],
            "orchestration.getWorktreeThreadIds" | "scheduledTasks.listWebhookDeliveries" | "scheduledTasks.getWebhookDelivery" => {
                let answer = match tag {
                    "orchestration.getWorktreeThreadIds" => self.svc.run(ListWorktreeThreads(payload)),
                    "scheduledTasks.listWebhookDeliveries" => self.svc.run(ListWebhookDeliveries(payload)),
                    _ => self.svc.run(ReadWebhookDelivery(payload)),
                };
                vec![self.answered(&id, tag, answer.map(Some))]
            }
            "subscribeProjectClones" => self.followed(id, tag, Ok(self.svc.answer(FollowClones)), Core::follow_project_clones),
            "attachments.createUploadUrl" | "attachments.delete" | "assets.createUrl" | "assets.persistChatAttachments" => {
                let answer = match tag {
                    "attachments.createUploadUrl" => self.svc.run(CreateUploadUrl(payload)).map(Some),
                    "attachments.delete" => self.svc.run(DeleteAttachment(payload)).map(|()| Some(Value::Null)),
                    "assets.createUrl" => self.svc.run(CreateAssetUrl(payload)).map(Some),
                    _ => self.svc.run(PersistChatAttachments(payload)).map(Some),
                };
                vec![self.answered(&id, tag, answer)]
            }
            "preview.open" | "preview.resize" | "preview.adjust" | "preview.close" | "preview.list" | "preview.reportStatus" => {
                let answer = match tag {
                    "preview.open" => self.svc.run(OpenPreview(payload)).map(Some),
                    "preview.resize" => self.svc.run(ResizePreview(payload)).map(Some),
                    "preview.adjust" => self.svc.run(AdjustPreview(payload)).map(Some),
                    "preview.close" => self.svc.run(ClosePreview(payload)).map(|()| Some(Value::Null)),
                    "preview.list" => self.svc.run(ListPreviews(payload)).map(Some),
                    _ => self.svc.run(ReportPreviewStatus(payload)).map(|()| None),
                };
                vec![self.answered(&id, tag, answer)]
            }
            "subscribePreviewEvents" => match self.svc.run(FollowPreviews) {
                Ok(cursor) => {
                    // The stream is open before the follower may send: a change it sends first would find no stream to go to
                    let stop = Arc::new(AtomicBool::new(false));
                    self.open(id.clone(), Kind::Followed { _stop: StopFollow(stop.clone()) }, 0, vec![]);
                    self.svc.follow_preview_events(cursor, id, self.setup_tx.clone(), stop);
                    vec![]
                }
                Err(failure) => vec![self.answered(&id, tag, Err(failure))],
            },
            "scheduledTasks.upsert" | "scheduledTasks.setEnabled" | "scheduledTasks.delete" | "scheduledTasks.runNow" | "scheduledTasks.rotateWebhookToken" => {
                let answer = match tag {
                    "scheduledTasks.upsert" => self.svc.run(SaveSchedule(payload)),
                    "scheduledTasks.setEnabled" => self.svc.run(EnableSchedule(payload)),
                    "scheduledTasks.delete" => self.svc.run(DeleteSchedule(payload)),
                    "scheduledTasks.runNow" => self.svc.run(RunSchedule(payload)),
                    _ => self.svc.run(RotateWebhookToken(payload)),
                };
                vec![self.answered(&id, tag, answer.map(Some))]
            }
            "scheduledTasks.subscribe" => self.followed(id, tag, self.svc.run(FollowSchedules), Core::follow_schedules),
            "server.getDatabaseStorage" => self.followed(id, tag, Ok(self.svc.answer(FollowStorage)), Core::follow_storage),
            _ if desktop_admin::handles(tag) => match self.svc.run(RunDesktopAdmin { tag, payload, principal: &self.principal }) {
                Ok(Admin::Answer(result)) => vec![rpc::exit_success(&id, Some(result))],
                Ok(Admin::Open(frames)) => {
                    self.open(id, Kind::Idle, 0, frames);
                    vec![]
                }
                Err(failure) => vec![self.answered(&id, tag, Err(failure))],
            },
            _ if desktop_vcs::handles(tag) => vec![self.answered(&id, tag, self.svc.run(RunDesktopVcs { tag, payload }).map(Some))],
            _ if desktop::handles(tag) => match self.svc.run(ReadDesktopThreads { tag, payload }) {
                Ok(Desk::Answer(result)) => vec![rpc::exit_success(&id, Some(result))],
                Ok(Desk::Finite(frames)) => {
                    self.open(id, Kind::Idle, 0, frames);
                    if let Some(stream) = self.streams.last_mut() {
                        stream.ending = true;
                    }
                    vec![]
                }
                Err(failure) => vec![self.answered(&id, tag, Err(failure))],
            },
            other => {
                self.svc.log("rpc.unsupported", &[("tag", other.to_string()), ("known", "true".into())]);
                vec![rpc::exit_failure(&id, wire::unsupported_error(other))]
            }
        }
    }

    /// The answer of a query: its result, the failure the RPC declares, or a defect when the payload does not decode.
    fn answered(&self, id: &Value, tag: &str, answer: Result<Option<Value>, QueryFailure>) -> Value {
        match answer {
            Ok(result) => rpc::exit_success(id, result),
            Err(QueryFailure::Defect(message)) => {
                self.svc.log("rpc.command.undecodable", &[("tag", tag.to_string())]);
                rpc::exit_defect(id, &message)
            }
            Err(QueryFailure::Error(error)) => {
                self.svc.log("rpc.refused", &[("tag", tag.to_string())]);
                rpc::exit_failure(id, error)
            }
        }
    }
}
