use crate::nx_cache::{checks, ran, set, Workspace};
use std::collections::BTreeSet;

#[test]
fn a_change_to_only_a_service_s_container_files_or_docs_reruns_none_of_its_typecheck_lint_or_unit_tests() {
    let w = Workspace::copy();
    let plan = w.plan("node-checks", &["on:node", "run:checks"], checks(&["@app/remote-chat-agent", "@app/leetcode-backend"]));
    let all = |name: &str, scripts: &[&str]| -> BTreeSet<String> { scripts.iter().map(|s| format!("{name} {s}")).collect() };
    let agent = all("@app/remote-chat-agent", &["typecheck", "lint", "test:unit"]);

    // Given every task passed once
    let (r, did) = w.run_lane("node-checks", &plan, &[]);
    assert_eq!(r.exit_code, 0, "{}", r.stderr);
    assert_eq!(did, agent.union(&all("@app/leetcode-backend", &["typecheck", "lint", "test:unit"])).cloned().collect::<BTreeSet<_>>());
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
        w.with_edit(file, || assert_eq!(w.run_lane("node-checks", &plan, &[]).1, ran(&[]), "{what}: {file}"));
    }
    // And when a source or a test of the package changes, Then its tasks run again
    w.with_edit("backend/remote-chat-agent/tests/e2e/added.ts", || assert_eq!(w.run_lane("node-checks", &plan, &[]).1, agent, "a TypeScript test"));
    w.with_edit("backend/remote-chat-agent/core/src/lib.rs", || assert_eq!(w.run_lane("node-checks", &plan, &[]).1, set(&["@app/remote-chat-agent typecheck", "@app/remote-chat-agent test:unit"]), "a source of a crate the package runs: its dependency, not the package's own file"));
}
