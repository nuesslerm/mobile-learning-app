use crate::nx_crates::{checks, every_check, every_flow, ran, Fixture, ALPHA, BETA, MISC};

#[test]
fn a_declared_glob_leaves_out_the_crates_nested_under_it() {
    // Given tool's flow tests read `clis/assets/**`, where the crate assets-gen sits, and run helper, in whose dir helper-plugin sits
    let f = Fixture::new();
    f.seed("flow", every_flow());

    // When a file under the declared dir or a nested crate changes, Then only a file the glob means reruns the groups
    f.check_cases(
        "flow",
        vec![
            ("a data file the flow tests declare", "clis/assets/logo.txt", ran(&[MISC, ALPHA, BETA])),
            ("a crate nested in that dir, which tool does not build", "clis/assets/gen/src/lib.rs", ran(&[])),
            ("a crate nested in a used crate's dir, which that crate does not build", "libraries/helper/plugin/src/lib.rs", ran(&[])),
        ],
    );
    // And the nested crate is a project of its own, checked on its own changes
    f.seed("rust-checks", every_check());
    f.check_cases("rust-checks", vec![("the nested crate", "clis/assets/gen/src/lib.rs", checks(&[], &["assets-gen"]))]);
}

#[test]
fn flow_uses_rejects_an_unknown_crate() {
    // Given the tool flow declares cross-workspace dependencies
    let f = Fixture::new();

    // When a declared crate is unknown, Then the graph refuses the plan and names the crate
    for (from, to, named) in [("uses = [\"helper\"]", "uses = [\"helpr\"]", "tool: [package.metadata.flow] uses names \"helpr\""), ("uses = [\"helper\"]", "uses = [\"helper\"]\ngroups = { legacy = [] }", "remove flow.groups and flow.shared")] {
        f.with_replace("clis/tool/Cargo.toml", from, to, || {
            let (r, did) = f.run_lane("flow");
            assert_eq!((r.exit_code, did), (1, ran(&[])), "{}\n{}", r.stdout, r.stderr);
            assert!(r.stderr.contains(named), "{named} not in: {}", r.stderr);
        });
    }
}

#[test]
fn integration_uses_rejects_an_unknown_crate() {
    // Given the integration chain runs binaries across workspaces
    let f = Fixture::new();

    // When a declared crate is unknown, Then the graph refuses the plan and names the crate
    f.with_replace("clis/chain/Cargo.toml", "uses = [\"svc\", \"helper\"]", "uses = [\"svcs\", \"helper\"]", || {
        let (r, did) = f.run_lane("integration");
        assert_eq!((r.exit_code, did), (1, ran(&[])), "{}\n{}", r.stdout, r.stderr);
        assert!(r.stderr.contains("chain: [package.metadata.integration] uses names \"svcs\""), "{}", r.stderr);
    });
}
