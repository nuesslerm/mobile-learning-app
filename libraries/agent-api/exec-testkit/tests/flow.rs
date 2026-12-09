//! The kit against the processes it is made of: the scripted CLI started as `claude`, `codex` and `opencode` (a real process that prints, logs,
//! calls a tool over HTTP, exits or hangs), the temporary repository (real git), and the recordings with the index that vouches for them.
exec_testkit::fake_entry!();

#[path = "flow/app_server.rs"]
mod app_server;
#[path = "flow/claude_live.rs"]
mod claude_live;
#[path = "flow/cli.rs"]
mod cli;
#[path = "flow/devserver.rs"]
mod devserver;
#[path = "flow/hosted.rs"]
mod hosted;
#[path = "flow/model.rs"]
mod model;
#[path = "flow/opencode_live.rs"]
mod opencode_live;
#[path = "flow/recordings.rs"]
mod recordings;
#[path = "flow/repo.rs"]
mod repo;
#[path = "flow/tap.rs"]
mod tap;
#[path = "flow/trace.rs"]
mod trace;
