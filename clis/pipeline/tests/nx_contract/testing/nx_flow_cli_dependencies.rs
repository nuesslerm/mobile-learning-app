use crate::nx_rerun::{check_flow_edits, flow_runs, FlowEdit};

#[test]
fn given_cached_flow_results_when_shared_cli_dependencies_change_then_only_the_affected_flows_rerun(
) {
    check_flow_edits(&[
        FlowEdit {
            scenario: "a crate the CLIs build, and the agent service reaches through its own dependencies",
            path: "clis/http/src/lib.rs",
            expected: flow_runs(&["@app/remote-chat-agent"], &["cli-http", "agent-config-sync", "cdp", "harness-flow", "knowledge", "wf", "rca", "wf-bench", "wf-bucket", "wf-harness", "wf-login", "pipeline", "secrets", "deploy", "wf-tailnet"]),
        },
        FlowEdit {
            scenario: "the kit every wf crate builds, and rca-exec, whose binary the agent service's flow tests run",
            path: "clis/wf-kit/src/infrastructure/args.rs",
            expected: flow_runs(&["@app/remote-chat-agent"], &["harness-flow", "knowledge", "agent-config-sync", "secrets", "rca", "wf-bench", "wf-bucket", "wf-harness", "wf-login", "pipeline", "deploy", "wf-tailnet", "wf"]),
        },
    ]);
}
