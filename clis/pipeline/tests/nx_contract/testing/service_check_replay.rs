use crate::nx_cache::{ran, set, Workspace};
use std::collections::BTreeSet;

#[test]
fn a_change_to_only_a_service_s_container_files_or_docs_reruns_none_of_its_typecheck_lint_or_unit_tests() {
    let w = Workspace::copy();
    let checks = || w.run_node_checks(&["@app/remote-chat-agent", "@app/leetcode-backend"]);
    let all = |name: &str, scripts: &[&str]| -> BTreeSet<String> { scripts.iter().map(|s| format!("{name} {s}")).collect() };
    let agent = all("@app/remote-chat-agent", &["typecheck", "lint", "test:unit"]);

    // Given every task passed once
    assert_eq!(checks(), agent.union(&all("@app/leetcode-backend", &["typecheck", "lint", "test:unit"])).cloned().collect::<BTreeSet<_>>());
    // When only a Dockerfile, a compose file or a doc of the package changes, Then none of them runs again
    let replayed = [
        ("the agent's Dockerfile", "backend/remote-chat-agent/Dockerfile"),
        ("the executor image's Dockerfile", "infra/rca-exec/Dockerfile"),
        ("the agent's compose file", "backend/remote-chat-agent/docker-compose.prod.yml"),
        ("a doc beside the sources", "backend/remote-chat-agent/core/NOTES.md"),
        ("the backend's Dockerfile", "backend/leetcode-backend/Dockerfile"),
        ("the backend's compose file", "backend/leetcode-backend/docker-compose.yml"),
    ];
    for (what, file) in replayed {
        w.with_edit(file, || assert_eq!(checks(), ran(&[]), "{what}: {file}"));
    }
    // And when a source or a test of the package changes, Then its tasks run again
    w.with_edit("backend/remote-chat-agent/tests/e2e/added.ts", || assert_eq!(checks(), agent, "a TypeScript test"));
    w.with_edit("backend/remote-chat-agent/core/src/lib.rs", || assert_eq!(checks(), set(&["@app/remote-chat-agent typecheck", "@app/remote-chat-agent test:unit"]), "a source of a crate the package runs"));
    assert_eq!(checks(), ran(&[]), "restored inputs");
}
