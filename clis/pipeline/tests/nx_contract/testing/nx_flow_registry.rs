use crate::nx_rerun::{check_flow_edits, flow_runs, FlowEdit};

#[test]
fn given_cached_flow_results_when_registry_dependency_sources_change_then_only_the_affected_flows_rerun(
) {
    check_flow_edits(&[
        FlowEdit {
            scenario:
                "the crate every service takes from the registry: no service flow test reruns",
            path: "backend/service-kit/src/infrastructure/heartbeat.rs",
            expected: flow_runs(&[], &[]),
        },
        FlowEdit {
            scenario: "a library a CLI and a service take from the registry",
            path: "libraries/rca-core/src/domain/opencode.rs",
            expected: flow_runs(&[], &["rca-core", "rca-ladder"]),
        },
    ]);
}
