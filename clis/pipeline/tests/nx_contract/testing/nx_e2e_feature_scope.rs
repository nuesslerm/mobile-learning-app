use crate::nx_rerun::{check_e2e_edits, E2eEdit};

#[test]
fn given_feature_scope_edits_when_probed_then_only_the_affected_e2e_tests_rerun() {
    check_e2e_edits(&[
        E2eEdit {
            scenario: "the leetcode feature's code",
            path: "frontend/mla-tamagui/features/leetcode/auth/LeetCodeBridge.tsx",
            browser: &["app-routes", "editor-typing", "voice-edit"],
            android: &[],
        },
        E2eEdit {
            scenario: "a feature package's code",
            path: "frontend/mla-tamagui/features/coding-agent/src/contracts/dispatchRuns.ts",
            browser: &["app-routes", "voice-edit"],
            android: &[],
        },
        E2eEdit {
            scenario: "a feature package no test names",
            path: "frontend/mla-tamagui/features/shell/src/index.ts",
            browser: &["app-routes"],
            android: &[],
        },
    ]);
}
