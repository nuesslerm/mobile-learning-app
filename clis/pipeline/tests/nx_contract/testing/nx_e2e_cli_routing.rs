use crate::nx_cache::ANDROID;
use crate::nx_rerun::{check_e2e_edits, E2eEdit};

#[test]
fn given_cli_routing_edits_when_probed_then_only_the_affected_e2e_tests_rerun() {
    check_e2e_edits(&[
        E2eEdit {
            scenario: "the rest of wf (owner, 18 Oct)",
            path: "clis/wf/src/main.rs",
            browser: &[],
            android: &[],
        },
        E2eEdit {
            scenario: "the runner that picks each unit's target",
            path: "clis/pipeline/src/infrastructure/e2e_run.rs",
            browser: &[],
            android: &ANDROID,
        },
        E2eEdit {
            scenario: "the resolver of the update an Android unit loads",
            path: "clis/pipeline/src/infrastructure/device_run.rs",
            browser: &[],
            android: &ANDROID,
        },
    ]);
}
