//! The hosted source control actions of the executor contract: pull and merge requests, runs, sign-in, clone and publish on GitHub or GitLab,
//! done by the executor machine's own `gh` and `glab` with the credentials that machine already holds (the service never holds a token).
//! The set is closed: a request names one action and typed arguments, and this crate validates every one so the executor never hands a CLI a
//! value it could read as an option, a path outside the workspace or shell syntax. Results are neutral: snake_case fields, times in
//! milliseconds, the same for both providers (`pr_*` serves GitHub pull requests and GitLab merge requests alike).

mod domain;
#[cfg(feature = "testing")]
pub mod testing;

pub use domain::types::*;
