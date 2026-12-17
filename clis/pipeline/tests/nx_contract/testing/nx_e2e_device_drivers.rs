use crate::nx_cache::{ANDROID, BROWSER};
use crate::nx_rerun::{check_e2e_edits, E2eEdit};

#[test]
fn given_device_drivers_edits_when_probed_then_only_the_affected_e2e_tests_rerun() {
    check_e2e_edits(&[
        E2eEdit {
            scenario: "the Android driver",
            path: "clis/harness-android/src/infrastructure/driver.rs",
            browser: &[],
            android: &ANDROID,
        },
        E2eEdit {
            scenario: "the browser driver",
            path: "clis/harness-browser/src/infrastructure/browser_launch.rs",
            browser: &BROWSER,
            android: &[],
        },
        E2eEdit {
            scenario: "the Lua API both drivers serve",
            path: "clis/harness-core/src/infrastructure/device/lua.rs",
            browser: &BROWSER,
            android: &ANDROID,
        },
        E2eEdit {
            scenario: "the command dispatcher both drivers serve",
            path: "clis/harness-core/src/infrastructure/device/commands.rs",
            browser: &BROWSER,
            android: &ANDROID,
        },
    ]);
}
