use crate::support::deploy_legs::check_pushes;

#[test]
fn unreleased_registry_inputs_select_no_images() {
    check_pushes(&[
        ("a wire contract crate's code, released to the registry, so with no release it is in no image", "libraries/agent-api/exec-fs/src/lib.rs", &[], false),
        ("a wire contract crate's loader of those exchanges", "libraries/agent-api/exec-fs/src/testing.rs", &[], false),
        ("the wire contracts' own workspace lockfile, which no image reads", "libraries/agent-api/Cargo.lock", &[], false),
        ("the agent.threads contract's code, released to the registry, so with no release it is in no image", "libraries/agent-api/agent-api-agent/src/domain/events.rs", &[], false),
        ("the attachments contract's code, released to the registry, so with no release it is in no image", "libraries/agent-api/agent-api-attachments/src/lib.rs", &[], false),
        ("the catalog contract's code, released to the registry, so with no release it is in no image", "libraries/agent-api/agent-api-catalog/src/lib.rs", &[], false),
        ("the agent API client, released to the registry, so with no release it is in no image", "libraries/agent-api/agent-api-client/src/infrastructure/client.rs", &[], false),
        ("the test kit's code, released to the registry, so with no release it is in no image", "libraries/agent-api/exec-testkit/src/testing/cli.rs", &[], false),
        ("the test kit's manifest, a dev-dependency the images take from the registry, so no image rebuilds", "libraries/agent-api/exec-testkit/Cargo.toml", &[], false),
        ("a library the agent service and the desktop's listener take from the registry", "libraries/rca-core/src/file_store.rs", &[], false),
        ("the agent API contracts the T3 and Orca servers build with, released to the registry, so with no release it is in no image", "libraries/agent-api/agent-api-workspace/src/domain/edit.rs", &[], false),
        ("the telemetry crate every Rust image takes from the registry", "libraries/logging/rust/src/infrastructure/oneshot.rs", &[], false),
    ]);
}
