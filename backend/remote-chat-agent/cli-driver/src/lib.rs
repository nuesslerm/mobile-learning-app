//! Running a provider CLI for a turn, without the transport and without the file system: `domain` (pure: what a CLI's protocol lines mean, which environment a
//! provider may see), `application` (each action on a turn in flight, over the live sessions of the CLIs) and `infrastructure` (those sessions, one protocol
//! each, which reach a process only through the `Linker` port). The service's adapter starts the processes; `ScriptedLinker` (feature `testing`) plays them in tests.

pub mod application;
pub mod domain;
pub mod infrastructure;

#[cfg(any(test, feature = "testing"))]
pub mod testing;
