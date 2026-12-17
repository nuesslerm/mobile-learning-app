use crate::nx_rerun::{check_e2e_edits, E2eEdit};

#[test]
fn given_feature_rings_edits_when_probed_then_only_the_affected_e2e_tests_rerun() {
    check_e2e_edits(&[
        E2eEdit {
            scenario: "an in-app feature's outer ring (ui)",
            path: "frontend/mla-tamagui/features/tamil-writing/ui/TamilCourseScreen.tsx",
            browser: &["app-routes", "tamil-writing"],
            android: &["tamil-native"],
        },
        E2eEdit {
            scenario: "an in-app feature's inner ring (data): unit tests cover it, e2e does not rerun",
            path: "frontend/mla-tamagui/features/tamil-writing/data/tamilCourse.ts",
            browser: &[],
            android: &[],
        },
        E2eEdit {
            scenario: "a new file in a feature's outer ring",
            path: "frontend/mla-tamagui/features/tamil-writing/ui/Added.tsx",
            browser: &["app-routes", "tamil-writing"],
            android: &["tamil-native"],
        },
    ]);
}
