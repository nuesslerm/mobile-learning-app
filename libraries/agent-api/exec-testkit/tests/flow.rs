//! The kit against the processes it is made of: the scripted CLI started as `claude`, `codex` and `opencode` (a real process that prints, logs,
//! calls a tool over HTTP, exits or hangs), the temporary repository (real git), and the recordings with the index that vouches for them.

#[path = "flow_units/testing/app_server.rs"]
mod app_server;
#[path = "flow_units/testing/claude_live.rs"]
mod claude_live;
#[path = "flow_units/testing/cli.rs"]
mod cli;
#[path = "flow_units/testing/devserver.rs"]
mod devserver;
#[path = "flow_units/testing/hosted.rs"]
mod hosted;
#[path = "flow_units/testing/model.rs"]
mod model;
#[path = "flow_units/testing/opencode_live.rs"]
mod opencode_live;
#[path = "flow_units/testing/recordings.rs"]
mod recordings;
#[path = "flow_units/testing/repo.rs"]
mod repo;
#[path = "flow_units/testing/tap.rs"]
mod tap;
#[path = "flow_units/testing/trace.rs"]
mod trace;
