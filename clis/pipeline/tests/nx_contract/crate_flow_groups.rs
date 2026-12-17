use crate::nx_crates::{every_flow, ran, Fixture, ALPHA, BETA, KIT_FLOW, TOOL_REST};

#[test]
fn a_flow_group_runs_again_only_for_its_module_the_shared_files_and_the_crates_it_builds() {
    // Given tool's flow tests are two groups (alpha names the crate tool-alpha, beta a fixture dir) sharing `tests/flow/support`
    let f = Fixture::new();
    f.seed("flow", every_flow());

    // When one file changes, Then exactly the groups that read it run, each filtered to its own module
    f.check_cases(
        "flow",
        vec![
            ("one group's module", "clis/tool/tests/flow/alpha.rs", ran(&[ALPHA])),
            ("the other group's module", "clis/tool/tests/flow/beta.rs", ran(&[BETA])),
            ("a fixture only one group names", "clis/tool/tests/fixtures/beta/case.json", ran(&[BETA])),
            ("the crate one group names", "clis/tool/alpha/src/lib.rs", ran(&[TOOL_REST, ALPHA])),
            ("a module in no group", "clis/tool/tests/flow/misc.rs", ran(&[TOOL_REST])),
            ("the support every group shares", "clis/tool/tests/flow/support/mod.rs", ran(&[TOOL_REST, ALPHA, BETA])),
            ("the suite's module list", "clis/tool/tests/flow.rs", ran(&[TOOL_REST, ALPHA, BETA])),
            ("the crate's own source", "clis/tool/src/main.rs", ran(&[TOOL_REST, ALPHA, BETA])),
            ("the crate's manifest", "clis/tool/Cargo.toml", ran(&[TOOL_REST, ALPHA, BETA])),
            ("a dependency no group names", "clis/kit/src/lib.rs", ran(&[KIT_FLOW, TOOL_REST, ALPHA, BETA])),
            ("another crate's flow test", "clis/kit/tests/flow.rs", ran(&[KIT_FLOW])),
        ],
    );
}
