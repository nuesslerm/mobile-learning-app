//! The use cases over the domain: `threads` (the engine: decide, append, project, notify, replay) and `turns` (what the engine asks of the
//! agents, and the loop that turns an agent's event stream into commands). They reach the outside only through `ports`.

pub mod ports;
pub mod threads;
pub mod turns;
