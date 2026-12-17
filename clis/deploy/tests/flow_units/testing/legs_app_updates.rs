use crate::support::deploy_legs::check_pushes;

#[test]
fn how_pnpm_connects_an_edit_to_the_app_determines_whether_it_publishes() {
    check_pushes(&[
        ("an in-app feature's code", "frontend/mla-tamagui/features/tamil-writing/data/tamilCourse.ts", &[], true),
        ("a library the app imports", "frontend/libraries/tamagui-design-system/src/organisms/collapsing-header.tsx", &[], true),
        ("the voice edit commands' validator, which the app bundles and the services never read", "frontend/mla-tamagui/features/leetcode/domain/voice/validator.ts", &[], true),
        ("a feature's unit test", "frontend/mla-tamagui/features/leetcode/auth/__tests__/webBridgeClient.test.ts", &[], false),
        ("the pnpm lockfile, no package moved", "pnpm-lock.yaml", &[], false),
        ("a markdown file inside the app", "frontend/mla-tamagui/AGENTS.md", &[], false),
        ("the workspace file that sets how packages install", "pnpm-workspace.yaml", &[], true),
    ]);
}
