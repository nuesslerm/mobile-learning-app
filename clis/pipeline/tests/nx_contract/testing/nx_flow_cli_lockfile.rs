use crate::nx_cache::CRATES;
use crate::nx_rerun::{expect_flow_runs, flow_runs, warm_flow_plan};

#[test]
fn given_cached_flow_results_when_cli_lockfile_changes_then_only_its_readers_rerun() {
    let (workspace, plan) = warm_flow_plan();
    let lockfile = "clis/Cargo.lock";
    let cli_crates: Vec<_> = CRATES
        .iter()
        .copied()
        .filter(|name| !matches!(*name, "rca-core" | "rca-ladder"))
        .collect();
    workspace.with_edit(lockfile, || {
        expect_flow_runs(
            &workspace,
            &plan,
            &flow_runs(&["@app/remote-chat-agent"], &cli_crates),
            "invalid CLI lockfile edit",
        );
    });
    let contents = std::fs::read_to_string(workspace.path(lockfile)).unwrap();
    let header = contents.lines().next().unwrap();
    workspace.with_replace(lockfile, header, &format!("{header} (a comment)"), || {
        expect_flow_runs(
            &workspace,
            &plan,
            &flow_runs(&[], &["deploy"]),
            "a comment in the CLI lockfile",
        );
    });
}
