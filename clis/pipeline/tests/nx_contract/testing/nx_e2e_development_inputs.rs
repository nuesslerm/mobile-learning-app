use crate::nx_rerun::{check_e2e_edits, E2eEdit};

#[test]
fn given_development_inputs_edits_when_probed_then_only_the_affected_e2e_tests_rerun() {
    check_e2e_edits(&[
        E2eEdit {
            scenario: "the lockfile, no package changed",
            path: "pnpm-lock.yaml",
            browser: &[],
            android: &[],
        },
        E2eEdit {
            scenario: "a patch file alone (pnpm records its hash in the lockfile)",
            path: "patches/sonner-native@0.26.4.patch",
            browser: &[],
            android: &[],
        },
        E2eEdit {
            scenario: "a feature's unit test",
            path: "frontend/mla-tamagui/features/leetcode/auth/__tests__/webBridgeClient.test.ts",
            browser: &[],
            android: &[],
        },
        E2eEdit {
            scenario: "a doc",
            path: "docs/plans/nx-cache/plan.md",
            browser: &[],
            android: &[],
        },
    ]);
}
