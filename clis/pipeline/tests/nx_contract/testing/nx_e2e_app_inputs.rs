use crate::nx_cache::{ANDROID, BROWSER};
use crate::nx_rerun::{check_e2e_edits, E2eEdit};

#[test]
fn given_app_inputs_edits_when_probed_then_only_the_affected_e2e_tests_rerun() {
    check_e2e_edits(&[
        E2eEdit {
            scenario: "the app shell",
            path: "frontend/mla-tamagui/app/_layout.tsx",
            browser: &BROWSER,
            android: &ANDROID,
        },
        E2eEdit {
            scenario: "a library every feature imports",
            path: "frontend/libraries/tamagui-design-system/src/organisms/collapsing-header.tsx",
            browser: &BROWSER,
            android: &ANDROID,
        },
        E2eEdit {
            scenario: "a library the app tooling imports outside the features",
            path: "libraries/browser-client/src/index.mjs",
            browser: &["app-routes"],
            android: &[],
        },
    ]);
}
