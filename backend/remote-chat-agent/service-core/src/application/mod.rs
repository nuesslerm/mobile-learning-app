//! The service's use cases: a one-shot run and what is kept of it, a voice edit, an edit-latency record, the journal, the panes and the leases of
//! the service group, and the problem reader. They reach the machine through ports (`ports`, and those of `remote-chat-agent-core`), which `rca-service` implements.

pub mod activity;
pub mod ask;
pub mod edits;
pub mod notifications;
pub mod panes;
pub mod ports;
pub mod problems;
pub mod runs;
pub mod service_logs;
