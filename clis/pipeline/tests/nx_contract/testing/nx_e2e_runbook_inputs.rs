use crate::nx_cache::{ANDROID, BROWSER};
use crate::nx_rerun::{check_e2e_edits, E2eEdit};

#[test]
fn given_runbook_inputs_edits_when_probed_then_only_the_affected_e2e_tests_rerun() {
    check_e2e_edits(&[
        E2eEdit {
            scenario: "one test case's script",
            path: "e2e/editor-typing.lua",
            browser: &["editor-typing"],
            android: &[],
        },
        E2eEdit {
            scenario: "the Android warm-up every Android test starts with",
            path: "e2e/warm-app.lua",
            browser: &[],
            android: &ANDROID,
        },
        E2eEdit {
            scenario: "an Android golden",
            path: "docs/runbooks/goldens/android/editor-two-sum-result.json",
            browser: &[],
            android: &ANDROID,
        },
        E2eEdit {
            scenario: "a browser golden",
            path: "docs/runbooks/goldens/browser/web-home.json",
            browser: &BROWSER,
            android: &[],
        },
    ]);
}
