use crate::nx_cache::BROWSER;
use crate::nx_rerun::{check_e2e_edits, E2eEdit};

#[test]
fn given_browser_runtime_edits_when_probed_then_only_the_affected_e2e_tests_rerun() {
    check_e2e_edits(&[
        E2eEdit {
            scenario: "the browser's page finder",
            path: "clis/harness-browser/src/infrastructure/browser_find.js",
            browser: &BROWSER,
            android: &[],
        },
        E2eEdit {
            scenario: "the server of the web export the browser tests load",
            path: "clis/pipeline/src/infrastructure/export_site.rs",
            browser: &BROWSER,
            android: &[],
        },
        E2eEdit {
            scenario: "the HTTP listener that server answers through",
            path: "clis/harness-core/src/infrastructure/staticd.rs",
            browser: &BROWSER,
            android: &[],
        },
        E2eEdit {
            scenario: "the CDP crate the browser driver runs on",
            path: "clis/cdp/src/infrastructure/attached.rs",
            browser: &BROWSER,
            android: &[],
        },
    ]);
}
