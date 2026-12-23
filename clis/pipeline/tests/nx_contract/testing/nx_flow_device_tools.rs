use crate::nx_rerun::{check_flow_edits, flow_runs, FlowEdit};

#[test]
fn given_cached_flow_results_when_device_tool_inputs_change_then_only_the_affected_flows_rerun() {
    check_flow_edits(&[
        FlowEdit {
            scenario: "the crate of `wf secret login` and the desktop's listener",
            path: "clis/wf-login/src/infrastructure/vnc/engine.rs",
            expected: flow_runs(&[], &["wf-login", "deploy", "wf"]),
        },
        FlowEdit {
            scenario: "the device harness crate",
            path: "clis/harness-core/src/infrastructure/device/lua.rs",
            expected: flow_runs(
                &[],
                &[
                    "harness-flow",
                    "wf-harness",
                    "wf-bench",
                    "pipeline",
                    "deploy",
                    "wf",
                ],
            ),
        },
    ]);
}
