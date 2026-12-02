//! The pure core of `wf mimic` (docs/plans/mimic/plan.md): characterization and differential testing of a candidate against a pinned
//! reference. A reference is recorded through a `Driver` into normalised cassettes with machine-checked provenance; replay feeds the
//! cassette's inputs to the candidate and diffs under declared rules and an allowlist. No I/O here: the `Store`, `Driver`, `Clock` and
//! `Rng` ports are owned by this crate, their adapters live in the thin `mimic` crate and their doubles in `testing`.

mod domain;

#[cfg(feature = "testing")]
pub mod testing;

pub use domain::{allowlist, cassette, corpus, crawl, differ, fixtures, gaps, import, json, ports, presets, record, record_tests, rng, rules, stabilize, stabilize_tests, t3_golden, usecase, wire};
