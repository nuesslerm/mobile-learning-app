//! What the server leaves in the trace. A binary of its own, as `use_case::testing` asks.
use serde_json::json;
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use t3_core::application::access::guests::{RedeemGuestLink, ShareWithGuest, SubmitAsGuest};
use t3_core::application::access::pairing::{MintPairingCode};
use t3_core::application::access::peers::{ListPeers, UnlinkPeer};
use t3_core::application::access::sessions::{AdmitSocket, ExchangePairingCode, IssueTicket, OpenBrowserSession, ReadSession, RevokeClient, RevokeOtherClients, RevokePairingLink};
use t3_core::application::attachments::{CreateAssetUrl, CreateUploadUrl, DeleteAttachment, OpenAsset, PersistChatAttachments, ReadAsset, UploadAttachment};
use t3_core::application::host::activity::{ReportClientActivity};
use t3_core::application::host::desktop_admin::{RunDesktopAdmin};
use t3_core::application::host::machine::{DescribeServer, FollowStorage, ReadHostResources, ScanAgentSessions};
use t3_core::application::mobile::checkouts::{EditCheckoutNote, LinkCheckoutPullRequest, ListCheckoutBranches, ReadCheckoutChanges, ReadCheckoutCommit, ReadCheckoutFile, ReadCheckoutHistory, ReadCheckoutPullRequest, ReadThreadCheckout, SwitchCheckoutBranch};
use t3_core::application::mobile::preferences::{EditWorkspacePreferences, ReadViewPreferences, SetViewPreferences};
use t3_core::application::mobile::sessions::{OpenSavedSession, ReadSessionContext};
use t3_core::application::mobile::tabs::{EditWorkspaceTabs, SendTerminalImage};
use t3_core::application::mobile::workspaces::{EditDisclosure, EditWorkspace, ListAgents, ListWorkspaces, ReadHome, ReadWorkspaceStatuses};
use t3_core::application::preview::tabs::{AdjustPreview, ClosePreview, FollowPreviews, ListPreviews, OpenPreview, ReportPreviewStatus, ResizePreview};
use t3_core::application::preview::viewer::{ViewPreview};
use t3_core::application::providers::catalog::{ReadServerConfig, RefreshProviders, UpdateProvider};
use t3_core::application::providers::settings::{UpdateSettings};
use t3_core::application::providers::sign_in::{AnswerProviderSignIn, CancelProviderSignIn, CompleteProviderSignIn, FollowProviderSignIn, ReconnectChatGpt, SignOutProvider, StartProviderSignIn};
use t3_core::application::providers::usage::{ReadUsage, SpendResetCredit};
use t3_core::application::pull_requests::changes::{CommentOnPullRequest, EditComment, EditPullRequest, MarkFilesViewed, ReactToComment, RefreshPullRequests, ReplyToReviewThread, ReportPullRequestState, RequestReviewers, ResolveReviewThread, RunPullRequestAction, SetLabels, SubmitReview};
use t3_core::application::pull_requests::checkout::{PreparePullRequestThread, ReadDiffFile};
use t3_core::application::pull_requests::clones::{CancelClone, FollowClones, RetryClone, StartClone};
use t3_core::application::pull_requests::guide::{GenerateReviewGuide, ReadReviewGuide};
use t3_core::application::pull_requests::lists::{ListLinkedThreads, ListPullRequests, ReadFilterOptions, ReadListStats};
use t3_core::application::pull_requests::one::{DownloadPullRequestDiff, ListLabelCandidates, ListReviewerCandidates, ReadActivity, ReadChangeBreakdown, ReadChecks, ReadPullRequest, ReadPullRequestDiff, ReadPullRequestPreview, ReadRouting, ReadRoutingIdentity, ReadStack, ReadSummary, ReadThreadComments, ReadViewedFiles};
use t3_core::application::pull_requests::source_control::{AwaitSignIn, CancelSignIn, DiscoverSourceControl, LookUpRepository, PublishRepository, ReadAppAccess, StartSignIn};
use t3_core::application::schedules::{DeleteSchedule, EnableSchedule, FollowSchedules, ListWebhookDeliveries, ReadWebhookDelivery, RotateWebhookToken, RunSchedule, SaveSchedule};
use t3_core::application::terminal::{ActOnTerminal, CloseTerminal, FollowTerminal, FollowTerminals, OpenTerminal};
use t3_core::application::threads::desktop::{ReadDesktopThreads};
use t3_core::application::threads::history::{ReadHistory, ReadTranscript};
use t3_core::application::threads::launch::{LaunchThread};
use t3_core::application::threads::reads::{ListArchivedThreads, ListOlderThreads, ReadChildWork, ReadCommandOutput, ReadFamily, ReadThreadLinks, ReadThreadTitles, ReadTurnItem, ReadWorkflowScript, SearchThreads, SuggestPrompt};
use t3_core::application::threads::runs::{AnswerSecret, DispatchCommand, ForceStopRun, ResumeRuns, StopWorkflow};
use t3_core::application::threads::snapshots::{FollowShell, FollowThread, ReadProjection, ReadProjects, ReadShell, ReadThread};
use t3_core::application::threads::triage::{PrepareTriage};
use t3_core::application::voice::{CancelVoiceDownload, DownloadVoiceModel, ListVoiceModels, ReadVoiceStatus, RefuseLongRecording, SelectVoiceModel, TranscribeVoice};
use t3_core::application::workspace::desktop_vcs::{RunDesktopVcs};
use t3_core::application::workspace::files::{BrowseFolder, ListFiles, ReadFile, ReadFileMetadata, SearchFiles, WriteFile};
use t3_core::application::workspace::projects::{CreateProject, CreateProjectFromThread, OpenScratchProject};
use t3_core::application::workspace::review::{ReadReviewDiff, ReadReviewFile};
use t3_core::application::workspace::stacked::{RunStackedAction};
use t3_core::application::workspace::vcs::{CreateRef, FollowBranch, FollowStatus, InitRepository, ListRefs, PullBranch, RefreshBranch, RefreshStatus, SwitchRef};
use t3_core::application::workspace::worktrees::{CancelSetup, CreateWorktree, FollowSetup, ListWorktreeThreads, ReadThreadDiff};
use t3_core::application::access::gates::EnvironmentRequest;
use t3_core::application::access::pairing::PairingRequest;
use t3_core::domain::command::Family;
use t3_core::ports::{CatalogModel, HostSample, ModelCatalog, NoteAction, StorageSample, Waiter};
use t3_core::testing::{FixedClock, FixedHost, FixedStorage, MemLog, MemStore, ScriptedAgent, SeqIds};
use t3_core::{mint_pairing, Engine, EnvironmentInfo, Parts, Principal, Service};
use use_case::testing::Traced;

struct NoModels;

impl ModelCatalog for NoModels {
    fn models(&self) -> Vec<CatalogModel> {
        vec![]
    }
}

/// Looks once.
struct Impatient;

impl Waiter for Impatient {
    fn wait(&self, _: &str, _: Duration, probe: &mut dyn FnMut() -> bool) -> bool {
        probe()
    }
}

/// Runs each message, whatever it answers.
macro_rules! ask {
    ($service:expr; $($message:expr),+ $(,)?) => { $( let _ = $service.run($message); )+ };
}

/// Runs each message that is made of the request's payload alone.
macro_rules! ask_with {
    ($service:expr, $payload:expr; $($message:ident),+ $(,)?) => { $( let _ = $service.run($message($payload)); )+ };
}

const USE_CASES: [&str; 193] = [
    "ShareWithGuest", "RedeemGuestLink", "SubmitAsGuest", "MintCode", "MintPairingCode", "ListPeers", "UnlinkPeer", "OpenBrowserSession", "RevokeClient",
    "RevokePairingLink", "RevokeOtherClients", "ExchangePairingCode", "ReadSession", "IssueTicket", "AdmitSocket", "CreateUploadUrl", "DeleteAttachment",
    "CreateAssetUrl", "PersistChatAttachments", "UploadAttachment", "OpenAsset", "ReadAsset", "ReportClientActivity", "RunDesktopAdmin",
    "ReadHostResources", "ScanAgentSessions", "FollowStorage", "DescribeServer", "EditCheckoutNote", "ReadCheckoutPullRequest", "LinkCheckoutPullRequest",
    "ListCheckoutBranches", "SwitchCheckoutBranch", "ReadCheckoutChanges", "ReadCheckoutFile", "ReadCheckoutCommit", "ReadCheckoutHistory",
    "ReadThreadCheckout", "ReadViewPreferences", "SetViewPreferences", "EditWorkspacePreferences", "ReadSessionContext", "OpenSavedSession",
    "SendTerminalImage", "EditWorkspaceTabs", "EditDisclosure", "ReadWorkspaceStatuses", "EditWorkspace", "ListAgents", "ReadHome", "ListWorkspaces",
    "OpenPreview", "ResizePreview", "AdjustPreview", "ClosePreview", "ListPreviews", "ReportPreviewStatus", "FollowPreviews", "ViewPreview",
    "ReadServerConfig", "RefreshProviders", "UpdateProvider", "UpdateSettings", "StartProviderSignIn", "AnswerProviderSignIn", "CompleteProviderSignIn",
    "CancelProviderSignIn", "SignOutProvider", "FollowProviderSignIn", "ReconnectChatGpt", "SpendResetCredit", "ReadUsage", "CommentOnPullRequest",
    "ReplyToReviewThread", "ResolveReviewThread", "ReactToComment", "EditComment", "RequestReviewers", "SetLabels", "SubmitReview", "EditPullRequest",
    "RunPullRequestAction", "ReportPullRequestState", "RefreshPullRequests", "MarkFilesViewed", "ReadDiffFile", "PreparePullRequestThread", "StartClone",
    "CancelClone", "RetryClone", "FollowClones", "ReadReviewGuide", "GenerateReviewGuide", "ListPullRequests", "ReadListStats", "ReadFilterOptions",
    "ListLinkedThreads", "ReadSummary", "ReadPullRequestPreview", "ReadRouting", "ReadRoutingIdentity", "ReadPullRequest", "ReadChecks", "ReadActivity",
    "ReadThreadComments", "ReadChangeBreakdown", "ListLabelCandidates", "ListReviewerCandidates", "ReadStack", "ReadPullRequestDiff",
    "DownloadPullRequestDiff", "ReadViewedFiles", "DiscoverSourceControl", "LookUpRepository", "PublishRepository", "ReadAppAccess", "StartSignIn",
    "AwaitSignIn", "CancelSignIn", "SaveSchedule", "EnableSchedule", "DeleteSchedule", "ListWebhookDeliveries", "ReadWebhookDelivery", "RunSchedule",
    "RotateWebhookToken", "FollowSchedules", "OpenTerminal", "ActOnTerminal", "CloseTerminal", "FollowTerminal", "FollowTerminals", "ReadDesktopThreads",
    "ReadHistory", "ReadTranscript", "LaunchThread", "ReadTurnItem", "SearchThreads", "ReadFamily", "ReadThreadTitles", "ReadThreadLinks", "ReadChildWork",
    "SuggestPrompt", "ListOlderThreads", "ListArchivedThreads", "ReadWorkflowScript", "ReadCommandOutput", "ForceStopRun", "StopWorkflow", "AnswerSecret",
    "ResumeRuns", "DispatchCommand", "ReadShell", "ReadProjects", "ReadThread", "FollowShell", "FollowThread", "ReadProjection", "PrepareTriage",
    "ReadVoiceStatus", "ListVoiceModels", "SelectVoiceModel", "DownloadVoiceModel", "CancelVoiceDownload", "TranscribeVoice", "RefuseLongRecording",
    "RunDesktopVcs", "WriteFile", "BrowseFolder", "ReadFileMetadata", "SearchFiles", "ListFiles", "ReadFile", "OpenScratchProject", "CreateProject",
    "CreateProjectFromThread", "ReadReviewDiff", "ReadReviewFile", "RunStackedAction", "RefreshStatus", "FollowStatus", "InitRepository", "RefreshBranch",
    "FollowBranch", "ListRefs", "SwitchRef", "CreateRef", "PullBranch", "ReadThreadDiff", "ListWorktreeThreads", "CreateWorktree", "CancelSetup",
    "FollowSetup",
];

#[test]
fn given_a_traced_server_when_every_use_case_is_run_then_each_is_a_span_under_its_own_name() {
    // Given a server over doubles with one project and one thread, a client that holds every scope, and what the server traces
    let traced = Traced::default();
    let _watching = traced.watch();
    let (store, clock, ids) = (Arc::new(MemStore::default()), Arc::new(FixedClock::at(1_793_491_200_000)), Arc::new(SeqIds::seeded(7)));
    let engine = Arc::new(Engine::new(store.clone(), clock.clone(), ids.clone()).unwrap());
    let env = EnvironmentInfo { id: "e1".into(), label: "test".into(), os: "linux".into(), arch: "arm64".into(), server_version: "0".into(), cwd: "/workspace".into() };
    let host = HostSample { cpu_count: 1, cpu_utilization: None, available_memory_bytes: 1, total_memory_bytes: 2 };
    let storage = StorageSample { database_bytes: 1, reclaimable_bytes: 0, incremental_vacuum: true, path: "/state".into() };
    let service = Service::new(Parts {
        env,
        auth: store.clone(),
        clock: clock.clone(),
        waiter: Arc::new(Impatient),
        ids: ids.clone(),
        log: Arc::new(MemLog::default()),
        catalog: Arc::new(NoModels),
        engine,
        agent: Arc::new(ScriptedAgent::default()),
        meta: store.clone(),
        host: Arc::new(FixedHost(Mutex::new(Ok(host)))),
        storage: Arc::new(FixedStorage(Mutex::new(Ok(storage)))),
        guest_host: None,
    });
    let pairing = mint_pairing(store.as_ref(), clock.as_ref(), ids.as_ref(), PairingRequest::default()).unwrap();
    let form = [("grant_type", "urn:ietf:params:oauth:grant-type:token-exchange"), ("subject_token", &pairing.code)].map(|(k, v)| (k.to_string(), v.to_string()));
    let token = service.run(ExchangePairingCode(&form)).unwrap();
    let bearer = format!("Bearer {}", token["access_token"].as_str().unwrap());
    let bearer = Some(bearer.as_str());
    let payload = json!({"threadId": "t1", "projectId": "p1", "cwd": "/workspace", "number": 1, "path": "a.txt", "provider": "github"});
    let request = EnvironmentRequest { authorization: bearer, protocol: Some("2") };
    let principal = Principal { token_id: "k1".into(), scopes: vec![], expires_at: 0 };
    let query = [("orchestrationProtocol".to_string(), "2".to_string())];

    // When every use case is run
    ask_with!(service, &payload;
        ShareWithGuest, RedeemGuestLink, UnlinkPeer, OpenBrowserSession, CreateUploadUrl, DeleteAttachment, CreateAssetUrl, PersistChatAttachments,
        ReportClientActivity, SetViewPreferences, OpenSavedSession, OpenPreview, ResizePreview, AdjustPreview, ClosePreview, ListPreviews,
        ReportPreviewStatus, RefreshProviders, UpdateProvider, UpdateSettings, StartProviderSignIn, AnswerProviderSignIn, CompleteProviderSignIn,
        CancelProviderSignIn, SignOutProvider, FollowProviderSignIn, ReconnectChatGpt, SpendResetCredit, ReadUsage, CommentOnPullRequest,
        ReplyToReviewThread, ResolveReviewThread, ReactToComment, EditComment, RequestReviewers, SetLabels, SubmitReview, EditPullRequest,
        RunPullRequestAction, ReportPullRequestState, RefreshPullRequests, MarkFilesViewed, ReadDiffFile, PreparePullRequestThread, StartClone,
        CancelClone, RetryClone, ReadReviewGuide, GenerateReviewGuide, ListPullRequests, ReadListStats, ReadFilterOptions, ListLinkedThreads,
        ReadSummary, ReadPullRequestPreview, ReadRouting, ReadRoutingIdentity, ReadPullRequest, ReadChecks, ReadActivity, ReadThreadComments,
        ReadChangeBreakdown, ListLabelCandidates, ListReviewerCandidates, ReadStack, ReadPullRequestDiff, ReadViewedFiles, LookUpRepository,
        PublishRepository, ReadAppAccess, StartSignIn, AwaitSignIn, CancelSignIn, SaveSchedule, EnableSchedule, DeleteSchedule,
        ListWebhookDeliveries, ReadWebhookDelivery, RunSchedule, RotateWebhookToken, OpenTerminal, CloseTerminal, LaunchThread, ReadTurnItem,
        SearchThreads, ReadFamily, ReadThreadTitles, ReadThreadLinks, ReadChildWork, SuggestPrompt, ListOlderThreads, ReadWorkflowScript,
        ReadCommandOutput, ForceStopRun, StopWorkflow, AnswerSecret, PrepareTriage, WriteFile, BrowseFolder, ReadFileMetadata, SearchFiles,
        ListFiles, ReadFile, CreateProject, CreateProjectFromThread, ReadReviewDiff, ReadReviewFile, RefreshStatus, FollowStatus, InitRepository,
        RefreshBranch, FollowBranch, ListRefs, SwitchRef, CreateRef, PullBranch, ListWorktreeThreads, CreateWorktree, CancelSetup,
    );
    ask!(service;
        SubmitAsGuest { session: "s1", share_param: "g1", body: &payload },
        MintPairingCode { header: bearer, body: &payload },
        ListPeers,
        RevokeClient { header: bearer, body: &payload },
        RevokePairingLink { header: bearer, body: &payload },
        RevokeOtherClients(bearer),
        ExchangePairingCode(&query),
        ReadSession(bearer),
        IssueTicket { header: bearer, use_: "rpc" },
        AdmitSocket(&query),
        UploadAttachment { token: "none", body: b"{}", content_length: None },
        OpenAsset("t1"),
        ReadAsset { id: "a1", offset: 0 },
        RunDesktopAdmin { tag: "server.getProcessDiagnostics", payload: &payload, principal: &principal },
        ReadHostResources,
        ScanAgentSessions,
        FollowStorage,
        DescribeServer,
        EditCheckoutNote { auth: bearer, checkout: "w1", action: NoteAction::Create },
        ReadCheckoutPullRequest { auth: bearer, checkout: Some("w1") },
        LinkCheckoutPullRequest { auth: bearer, body: payload.clone() },
        ListCheckoutBranches { auth: bearer, checkout: Some("w1") },
        SwitchCheckoutBranch { auth: bearer, body: payload.clone() },
        ReadCheckoutChanges { auth: bearer, checkout: Some("w1") },
        ReadCheckoutFile { auth: bearer, checkout: Some("w1"), head: None, base: None, path: None, old_path: None },
        ReadCheckoutCommit { auth: bearer, checkout: Some("w1"), sha: None },
        ReadCheckoutHistory { auth: bearer, checkout: Some("w1"), head: None, base: None, offset: None },
        ReadThreadCheckout { auth: bearer, thread: "t1", selected: Some("w1") },
        ReadViewPreferences,
        EditWorkspacePreferences { authorization: bearer, patch: Some(&payload) },
        ReadSessionContext { request: &request, thread: "t1", saved_tabs: false },
        SendTerminalImage { auth: bearer, checkout: "w1", jpeg: b"{}" },
        EditWorkspaceTabs { auth: bearer, checkout: "w1", body: None },
        EditDisclosure { auth: bearer, edit: Some(&payload) },
        ReadWorkspaceStatuses(bearer),
        EditWorkspace { auth: bearer, body: payload.clone() },
        ListAgents(bearer),
        ReadHome(bearer),
        ListWorkspaces { auth: bearer, checkout: Some("w1") },
        FollowPreviews,
        ViewPreview(&query),
        ReadServerConfig,
        FollowClones,
        DownloadPullRequestDiff { request: &request, body: b"{}" },
        DiscoverSourceControl,
        FollowSchedules,
        ActOnTerminal { tag: "terminal.write", payload: &payload },
        FollowTerminal { payload: &payload, attach: false },
        FollowTerminals,
        ReadDesktopThreads { tag: "orchestration.getThreadNavigation", payload: &payload },
        ReadHistory { request: &request, thread: "t1", query: &query },
        ReadTranscript { request: &request, thread: "t1" },
        ListArchivedThreads,
        ResumeRuns,
        DispatchCommand { family: Family::Thread, raw: &payload },
        ReadShell(&request),
        ReadProjects(bearer),
        ReadThread { request: &request, thread: "t1", include_layout: false },
        FollowShell { after: None },
        FollowThread { thread: "t1", after: None },
        ReadProjection("t1"),
        ReadVoiceStatus(bearer),
        ListVoiceModels { authorization: bearer, query: &query },
        SelectVoiceModel { authorization: bearer, body: b"{}" },
        DownloadVoiceModel { authorization: bearer, body: b"{}" },
        CancelVoiceDownload { authorization: bearer, body: b"{}" },
        TranscribeVoice { authorization: bearer, body: b"{}" },
        RefuseLongRecording(bearer),
        RunDesktopVcs { tag: "vcs.listCommits", payload: &payload },
        OpenScratchProject,
        RunStackedAction { payload: &payload, id: payload.clone(), to: channel().0, stop: Arc::default() },
        ReadThreadDiff { payload: &payload, whole: false },
        FollowSetup("t1"),
    );

    // Then each one is in the trace under its own name, and nothing else is
    let answered = traced.answered();
    let mut expected = USE_CASES;
    expected.sort();
    assert_eq!(answered.keys().map(String::as_str).collect::<Vec<_>>(), expected);
}
