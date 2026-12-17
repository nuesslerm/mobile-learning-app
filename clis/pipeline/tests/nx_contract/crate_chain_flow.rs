use crate::nx_crates::{every_flow, ran, Fixture, ALPHA, BETA, CHAIN_FLOW, HELPER_FLOW, SVC_FLOW, TOOL_REST};

#[test]
fn chain_flow_keys_on_its_own_inputs() {
    // Given the chain flow tasks have passed
    let f = Fixture::new();
    f.seed("flow", every_flow());

    // When each file changes, Then only the flow tasks that use it run again
    f.check_cases(
        "flow",
        vec![
            ("the service binary's source", "backend/svc/rs/src/main.rs", ran(&[SVC_FLOW])),
            ("the service workspace's manifest", "backend/svc/Cargo.toml", ran(&[SVC_FLOW])),
            ("the table the integration tests name", "clis/rows/table.json", ran(&[])),
            ("the chain's own source", "clis/chain/src/main.rs", ran(&[CHAIN_FLOW])),
            ("the chain's flow test", "clis/chain/tests/flow.rs", ran(&[CHAIN_FLOW])),
            ("the helper the chain's integration tests run", "libraries/helper/src/main.rs", ran(&[HELPER_FLOW, TOOL_REST, ALPHA, BETA, SVC_FLOW])),
        ],
    );
}
