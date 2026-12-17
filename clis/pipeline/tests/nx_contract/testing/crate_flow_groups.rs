use crate::nx_crates::{every_flow, ran, Fixture, ALPHA, BETA, KIT_FLOW, MISC};

#[test]
fn a_flow_unit_replays_unless_its_module_shared_files_or_dependencies_change() {
    // Given tool's flow tests own three modules sharing `tests/flow/support` and the built crate's dependencies
    let f = Fixture::new();
    f.seed("flow", every_flow());

    // When one file changes, Then exactly the units that read it run
    f.check_cases(
        "flow",
        vec![
            ("one group's module", "clis/tool/tests/flow_units/testing/alpha.rs", ran(&[ALPHA])),
            ("the other group's module", "clis/tool/tests/flow_units/testing/beta.rs", ran(&[BETA])),
            ("a nested dependency", "clis/tool/alpha/src/lib.rs", ran(&[MISC, ALPHA, BETA])),
            ("the third module", "clis/tool/tests/flow_units/testing/misc.rs", ran(&[MISC])),
            ("the support every group shares", "clis/tool/tests/flow/support/mod.rs", ran(&[MISC, ALPHA, BETA])),
            ("the suite's module list", "clis/tool/tests/flow.rs", ran(&[MISC, ALPHA, BETA])),
            ("the crate's own source", "clis/tool/src/main.rs", ran(&[MISC, ALPHA, BETA])),
            ("the crate's manifest", "clis/tool/Cargo.toml", ran(&[MISC, ALPHA, BETA])),
            ("a dependency no group names", "clis/kit/src/lib.rs", ran(&[KIT_FLOW, MISC, ALPHA, BETA])),
            ("another crate's flow test", "clis/kit/tests/flow.rs", ran(&[KIT_FLOW])),
        ],
    );

    // When a shared helper is made a test, Then it cannot slip outside the cached modules.
    f.with_replace(
        "clis/tool/tests/flow/support/mod.rs",
        "pub fn tool() {}",
        "pub fn tool() {}\n#[tokio::test]\nasync fn unowned() {}",
        || {
            let (run, _) = f.run_lane("flow");
            assert_ne!(run.exit_code, 0, "{}", run.stdout);
        },
    );
}
