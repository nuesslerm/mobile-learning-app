//! `wf lib`: versioned shared libraries. A release goes through a `Publisher` port (our `registry/` directory as a static Cargo sparse registry,
//! or any registry with Cargo's publish API); `status`, `outdated` and `retarget` read the lockfiles and `libraries.json`, so a new
//! registry kind is one adapter. `domain` is pure, `ports` is what it needs, `adapters` implement them, `wiring` is the one place
//! that picks them (plan `docs/plans/versioned-libraries/plan.md`).

pub mod infrastructure;
pub mod domain;

use infrastructure::verbs;
#[cfg(feature = "testing")]
pub mod testing;

pub use infrastructure::help_table::HELP;

/// What the thin binary mounts.
pub const COMMANDS: &[(&str, wf_kit::cli::Handler)] = &[("lib", verbs::run)];

pub use infrastructure::verbs::run;

pub use domain::{ports};

pub use infrastructure::{usecases};
