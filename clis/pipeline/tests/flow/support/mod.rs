//! The doubles of the flow tests: the shared test kit, which runs `pipeline` (or `WF_BIN`) with stubs first on its PATH.
pub use wf_testkit::*;

pub fn lane_plan(lane: &str, tags: &[&str], mut tests: Vec<serde_json::Value>) -> serde_json::Value {
    for test in &mut tests {
        test["lane"] = serde_json::json!(lane);
    }
    serde_json::json!({"lanes": {lane: tags}, "tests": tests})
}

pub fn lane_task(kind: &str, id: &str, unit: &str) -> serde_json::Value {
    serde_json::json!({"kind": kind, "nxTask": id, "unit": unit})
}

/// `git` for a test's throwaway repository: a commit made with explicit paths runs the pre-commit hook with GIT_INDEX_FILE set to the real
/// repository's temporary index, which `wf` (clean environment) never sees, so the test's staging must not use it either.
pub fn git_command() -> std::process::Command {
    let mut command = std::process::Command::new("git");
    for var in ["GIT_INDEX_FILE", "GIT_DIR", "GIT_WORK_TREE", "GIT_PREFIX"] {
        command.env_remove(var);
    }
    command
}
