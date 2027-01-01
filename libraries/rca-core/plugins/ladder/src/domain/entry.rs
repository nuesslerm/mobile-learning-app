//! The entry tests: a model may work on a job type once it has passed each case of it (`data/entry-tests/<job type>/<case>/`).
//! A case is `case.json` (the prompt, and whether the run writes files), `files/` (what the model is sent), `hidden/` (the check it is
//! not sent) and `solution/` (an answer that passes, which keeps the check honest).
use crate::domain::table::Passed;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

const ENTRY_RESULTS_JSON: &str = include_str!("../../data/entry-results.json");

/// How one model did, by job type; a job type it was not tested on is in neither.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EntryResult {
    /// The day of the last test, as `2027-01-01`.
    pub tested_at: String,
    pub passed: BTreeSet<String>,
    /// The first case it failed, and what the check said.
    pub failed: BTreeMap<String, String>,
}

/// Results by `provider/model`.
pub type EntryResults = BTreeMap<String, EntryResult>;

/// The results the repository ships, written by `wf rca models --test`.
pub fn entry_results() -> EntryResults {
    serde_json::from_str(ENTRY_RESULTS_JSON).expect("entry-results.json is valid")
}

pub fn passed(results: &EntryResults) -> Passed {
    results.iter().map(|(model, result)| (model.clone(), result.passed.clone())).collect()
}

/// The directory of a job type's cases: `implementer:unit` is `implementer-unit`.
pub fn directory(job: &str) -> String {
    job.replace(':', "-")
}
