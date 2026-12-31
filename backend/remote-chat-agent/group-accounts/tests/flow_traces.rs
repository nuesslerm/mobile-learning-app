//! What the groups leave in the trace. A binary of its own, as `use_case::testing` asks.
use agent_api_accounts::{ResetOutcome, Updated};
use rca_agent_core::{AgentApi, Build, Group};
use rca_cli_driver::domain::Driver;
use rca_exec_channel::Registry;
use rca_group_accounts::testing::{Ending, LoginScript, MemoryDirs, ScriptedAccounts, ScriptedLogin, ScriptedModelApi};
use rca_group_accounts::{AccountsGroup, GitAiGroup, Sessions};
use serde_json::json;
use std::sync::Arc;
use use_case::testing::Traced;

#[tokio::test]
async fn given_traced_accounts_on_a_host_with_no_executor_when_each_method_is_asked_then_each_use_case_is_a_span_with_its_outcome() {
    // Given Claude signed in, a Codex login that waits for a person, and no workspace to write a message for
    let traced = Traced::default();
    let _watching = traced.watch();
    let dirs = MemoryDirs::new();
    dirs.sign_in(Driver::ClaudeAgent);
    let login = ScriptedLogin::new(dirs.clone());
    login.script(Driver::Codex, LoginScript::new(&["Open https://login.example.test/device to sign in.", "Enter the code ABCD-1234 there."], Ending::Waits));
    login.script(Driver::ClaudeAgent, LoginScript::new(&["Open https://login.example.test/paste to sign in."], Ending::Waits));
    let accounts = ScriptedAccounts::new();
    accounts.with_spend(Driver::Codex, Ok(ResetOutcome::Reset));
    accounts.with_update(Driver::ClaudeAgent, Ok(Updated { ok: true, exit_code: 0, output: String::new(), version: None }));
    let executors: Arc<Registry> = Arc::default();
    let groups: Vec<Arc<dyn Group>> = vec![Arc::new(AccountsGroup::new(Arc::new(Sessions::new(dirs, login)), accounts)), Arc::new(GitAiGroup::new(executors, ScriptedModelApi::replying("a message", "m")))];
    let api = AgentApi::new(groups).unwrap();

    // When each method is asked: the first login is Codex's, the second Claude's
    for (method, params) in [
        ("provider.select", json!({"provider": "claudeAgent"})),
        ("provider.auth.start", json!({"provider": "codex"})),
        ("provider.auth.complete", json!({"auth": "auth-1", "timeout_ms": 1})),
        ("provider.auth.subscribe", json!({"auth": "auth-1"})),
        ("provider.auth.cancel", json!({"auth": "auth-1"})),
        ("provider.auth.start", json!({"provider": "claudeAgent"})),
        ("provider.auth.respond", json!({"auth": "auth-2", "text": "code"})),
        ("provider.list", json!({})),
        ("provider.subscribe", json!({})),
        ("usage.summary", json!({})),
        ("provider.resetCredit", json!({"provider": "codex"})),
        ("provider.update", json!({"provider": "claudeAgent"})),
        ("provider.logout", json!({"provider": "claudeAgent"})),
        ("git.generateCommitMessage", json!({"workspace": "w"})),
        ("git.generatePullRequestFields", json!({"workspace": "w", "base": "main"})),
    ] {
        api.dispatch_text(Build { version: "1", commit: "c" }, &json!({"id": 1, "method": method, "params": params}).to_string()).await;
    }

    // Then each use case is in the trace under its own name, with how it ended
    let answered = traced.answered();
    let answered: Vec<_> = answered.iter().map(|(name, outcomes)| (name.as_str(), outcomes.iter().map(|o| o.as_ref()).collect::<Vec<&str>>())).collect();
    assert_eq!(answered, [
        ("AnswerPrompt", vec!["ok"]),
        ("CancelSignIn", vec!["ok"]),
        ("FollowProviders", vec!["ok"]),
        ("FollowSignIn", vec!["ok"]),
        ("ListProviders", vec!["ok"]),
        ("SelectProvider", vec!["ok"]),
        ("ShowUsage", vec!["ok"]),
        ("SignOut", vec!["ok"]),
        ("SpendResetCredit", vec!["ok"]),
        ("StartSignIn", vec!["ok", "ok"]),
        ("UpdateProvider", vec!["ok"]),
        ("WaitForSignIn", vec!["ok"]),
        ("WriteCommitMessage", vec!["error"]),
        ("WritePullRequestFields", vec!["error"]),
    ]);
}
