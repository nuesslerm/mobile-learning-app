//! The pty actions of the executor contract: a terminal the executor owns at its workspace. `pty_open` starts the executor's shell on a pty,
//! `pty_attach` streams the pty's output as binary frames (`encode_frame`) numbered by byte offset, so a client that lost its stream resumes
//! with `after_offset`. Names are `[A-Za-z0-9_.-]`, chosen by the caller; sizes and environment are checked here, the cwd by the executor.

mod domain;
#[cfg(feature = "testing")]
pub mod testing;

pub use domain::types::*;
