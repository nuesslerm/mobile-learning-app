//! The methods the front doors serve against the contracts'.
use crate::{GIT_AI_SERVED, SERVED};
use agent_api_accounts as api;
use agent_api_git::ai;

#[test]
fn given_the_served_rows_when_compared_with_the_contracts_then_each_method_is_there_in_order_and_only_git_ai_calls_an_executor_action() {
    // Given the rows of the two groups
    // Then accounts serves the contract's methods in order calling only cli_detect, the login actions and the account actions, and git.ai calls git_diff
    assert_eq!(SERVED.iter().map(|s| s.method).collect::<Vec<_>>(), api::METHODS);
    assert!(SERVED.iter().all(|s| s.actions.iter().all(|a| ["cli_detect", "login_start", "login_send", "login_status", "login_cancel", "logout", "cli_update", "codex_app_server_request", "claude_account_request"].contains(a))));
    for action in ["login_start", "login_send", "login_status", "login_cancel", "logout", "cli_update", "codex_app_server_request", "claude_account_request"] {
        assert!(SERVED.iter().any(|s| s.actions.contains(&action)), "no accounts row calls {action}");
    }
    assert_eq!(GIT_AI_SERVED.iter().map(|s| (s.method, s.actions.to_vec())).collect::<Vec<_>>(), [(ai::GENERATE_COMMIT_MESSAGE, vec![exec_git::GIT_DIFF]), (ai::GENERATE_PULL_REQUEST_FIELDS, vec![exec_git::GIT_COMPARE, exec_git::GIT_DIFF])]);
}
