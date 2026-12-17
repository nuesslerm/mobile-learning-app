use crate::support::deploy_legs::check_pushes;

#[test]
fn backend_edits_select_only_the_images_that_build_from_them() {
    check_pushes(&[
        ("the Metro server's compose project", "infra/oracle-cloud/metro-runner/docker-compose.prod.yml", &[], false),
        ("one service's code", "backend/leetcode-backend/service/src/main.rs", &["leetcode-backend"], false),
        ("the agent service's code", "backend/remote-chat-agent/service/src/api/app.rs", &["remote-chat-agent"], false),
        ("the agent.threads group's code, a crate of the agent service", "backend/remote-chat-agent/group-agent/src/application/group.rs", &["remote-chat-agent"], false),
        ("the workspace groups' code, a crate of the agent service", "backend/remote-chat-agent/group-workspace/src/application/worktrees.rs", &["remote-chat-agent"], false),
        ("the catalog group's code, a crate of the agent service", "backend/remote-chat-agent/group-catalog/src/application/service.rs", &["remote-chat-agent"], false),
        ("the recorded answers of the retired voice edit library, which the agent service's flow test replays and no image holds", "backend/remote-chat-agent/service/tests/fixtures/voice-edit-dsl/answers.jsonl", &[], false),
        ("a service's crate", "backend/reporting-service/service/src/main.rs", &["reporting-service"], false),
        ("a blank line in a service's own workspace manifest", "backend/reporting-service/Cargo.toml", &[], false),
        ("the kit every Rust service takes from the registry", "backend/service-kit/src/lib.rs", &[], false),
        ("a blank line in the shared backend workspace manifest", "backend/Cargo.toml", &[], false),
        ("a service's readme", "backend/leetcode-backend/README.md", &[], false),
    ]);
}
