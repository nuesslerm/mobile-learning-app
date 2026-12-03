//! System implementations of the core's executor port and the channel client that serves it.
pub mod artifacts;
pub mod browser;
pub mod browser_proxy;
mod claude_task_output;
pub mod exec_channel;
pub mod git;
pub mod hosted;
pub mod local_executor;
pub mod logins;
pub mod mcp;
pub mod opencode_bridge;
pub mod preview;
pub mod provider_account;
pub mod pty;
pub mod sampling;
pub mod sessions;
pub mod help_table;
pub mod verbs;
