//! The thread view of remote-chat-agent without its transport: `domain` (the event-sourced rules, pure), `application` (each action on the
//! threads and on the turns agents run, which reach agents and disks only through ports) and `infrastructure` (the engine and the
//! orchestrator, their front doors). The service's flow tests drive it through the service's router.

pub mod application;
pub mod domain;
pub mod infrastructure;

#[cfg(any(test, feature = "testing"))]
pub mod testing;
