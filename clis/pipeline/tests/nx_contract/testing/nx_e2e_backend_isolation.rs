use crate::nx_rerun::{check_e2e_edits, E2eEdit};

#[test]
fn given_backend_isolation_edits_when_probed_then_only_the_affected_e2e_tests_rerun() {
    check_e2e_edits(&[
        E2eEdit {
            scenario: "the backend a test calls",
            path: "backend/remote-chat-agent/service/src/api/app.rs",
            browser: &[],
            android: &[],
        },
        E2eEdit {
            scenario: "a crate that backend builds",
            path: "libraries/rca-core/src/file_store.rs",
            browser: &[],
            android: &[],
        },
        E2eEdit {
            scenario: "a service no test calls",
            path: "backend/leetcode-backend/service/src/main.rs",
            browser: &[],
            android: &[],
        },
    ]);
}
