use crate::nx_crates::{ran, Fixture, Ran};
use crate::support::lane_task;

const TIERED: [&str; 6] = ["plain", "flagged", "detected", "quoted", "waived", "leaning"];

/// The tier fixture's tasks: each crate's flow test and its clippy run.
fn tier_tasks(crates: &[&str]) -> Ran {
    crates.iter().flat_map(|c| [format!("test {c} flow"), format!("clippy {c}")]).collect()
}

fn tier_plan(f: &Fixture) {
    let flows = TIERED.map(|c| lane_task("flow", &format!("crate-{c}:cargo-flow"), &format!("crate-{c}")));
    f.plan("flow", &["run:flow"], flows.into_iter().collect());
    let clippy = TIERED.map(|c| lane_task("clippy", &format!("crate-{c}:cargo-clippy"), &format!("crate-{c}")));
    f.plan("rust-checks", &["on:rust", "run:checks"], clippy.into_iter().collect());
}

/// Both stages of the tier fixture on the platform the fixture is set to.
fn tier_runs(f: &Fixture) -> Ran {
    f.runs("flow").into_iter().chain(f.runs("rust-checks")).collect()
}

#[test]
fn only_a_crate_in_the_platform_tier_runs_again_on_another_platform_and_its_dependents_do_not() {
    // Given six crates, each task passed once on x86_64: one flagged `platform = true`, one that reads the pointer width in code, one whose only
    // hits sit in comments and strings or name the OS, one with a hit its manifest waives, a dependent of the flagged one, and a plain one
    let f = Fixture::new();
    tier_plan(&f);
    assert_eq!(tier_runs(&f), tier_tasks(&TIERED), "the first run runs every task");
    assert_eq!(tier_runs(&f), ran(&[]), "nothing changed, nothing runs");

    // When the same commit is checked out on arm64, Then exactly the flagged and the detected crate run again, each in all its cargo tasks
    f.platform.set("linux-arm64");
    assert_eq!(tier_runs(&f), tier_tasks(&["flagged", "detected"]), "the platform tier");
    // And what x86_64 passed still replays there
    f.platform.set("linux-x64");
    assert_eq!(tier_runs(&f), ran(&[]), "back on x86_64 every pass replays");

    // When a plain crate gains a CPU-dependent cfg in code, Then it is in the platform tier from that edit on: x86_64 runs it for the edit, arm64 again
    f.with_replace("tiers/plain/src/lib.rs", "pub fn id() {}", "pub fn id() -> bool {\n    cfg!(target_arch = \"aarch64\")\n}", || {
        assert_eq!(tier_runs(&f), tier_tasks(&["plain"]), "the edit on x86_64");
        f.platform.set("linux-arm64");
        assert_eq!(tier_runs(&f), tier_tasks(&["plain"]), "the gained cfg on arm64");
        f.platform.set("linux-x64");
    });
    // And once the edit is back it is plain again: its old pass replays on either platform
    assert_eq!(tier_runs(&f), ran(&[]), "the plain crate on x86_64");
    f.platform.set("linux-arm64");
    assert_eq!(tier_runs(&f), ran(&[]), "the plain crate on arm64");
}
