//! The opencode adapter of the service: `OpencodeBackend` is the thread engine's `Backend` and the routes' `Gateway`, over the `Opencode` port
//! (the executor's bridge in the service).

mod infrastructure;

pub use infrastructure::backend::{EventMapper, OpencodeBackend};
