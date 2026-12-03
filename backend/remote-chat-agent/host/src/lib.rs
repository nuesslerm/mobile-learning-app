//! The host adapters of the service: what spawns processes and touches the disk behind the ports of `rca-service-core` and
//! `remote-chat-agent-core`: `System` (`Commands`), `Processes` (the CLI driver's `Linker`), `HostFiles` (`WorkspaceFiles`), `FileStore`
//! (the thread event log), `Documents` (`DocumentText`) and `Hosts`, the ladder's `RunHost` for a one-shot run.


mod infrastructure;

pub use infrastructure::docs::Documents;
pub use infrastructure::exec::{inherited, provider_command, supervise, Processes, Supervised};
pub use infrastructure::file_store::FileStore;
pub use infrastructure::files::HostFiles;
pub use infrastructure::proc::System;
pub use infrastructure::runs::Hosts;
