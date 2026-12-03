//! The `accounts` group (`libraries/agent-api/agent-api-accounts`) and the `git.ai` sub-group (`git.generateCommitMessage` and `git.generatePullRequestFields`, in
//! `agent-api-git`). The accounts hold no token: each provider's CLI keeps its login in a directory of its own (`ProviderDirs`), a login is a
//! session over the CLI's login command (`ProviderLogin`, read for the address and code it prints), and what the service asks a model itself
//! goes through `ModelApi`; the providers' own accounts (limits, a reset credit, a CLI's update) are asked at the executor through `ProviderAccounts`. The ports are this crate's; the service implements them and `testing` doubles them.

mod application;
mod domain;

#[cfg(any(test, feature = "testing"))]
pub mod testing;

pub use application::accounts::{AccountsGroup, SERVED};
pub use application::host::{HostAccounts, HostDirs, HostLogin};
pub use application::git_ai::{commit_message_prompt, pull_request_prompt, read_pull_request_fields, tidy_message, GitAiGroup, GIT_AI_SERVED, PULL_REQUEST_SYSTEM};
pub use application::ports::{AccountError, Completed, Completion, LoginRun, ModelApi, ModelError, ProviderAccounts, ProviderDirs, ProviderLogin};
pub use application::sessions::Sessions;
