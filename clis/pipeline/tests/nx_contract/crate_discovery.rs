use crate::nx_crates::{checks, every_check, every_flow, lock, manifest, put_file, ran, Fixture, ALPHA, BETA, TOOL_REST};
use crate::support::repo_root;
use serde_json::{json, Value};

#[test]
fn a_declared_glob_leaves_out_the_crates_nested_under_it() {
    // Given tool's flow tests read `clis/assets/**`, where the crate assets-gen sits, and run helper, in whose dir helper-plugin sits
    let f = Fixture::new();
    f.seed("flow", every_flow());

    // When a file under the declared dir or a nested crate changes, Then only a file the glob means reruns the groups
    f.check_cases(
        "flow",
        vec![
            ("a data file the flow tests declare", "clis/assets/logo.txt", ran(&[TOOL_REST, ALPHA, BETA])),
            ("a crate nested in that dir, which tool does not build", "clis/assets/gen/src/lib.rs", ran(&[])),
            ("a crate nested in a used crate's dir, which that crate does not build", "libraries/helper/plugin/src/lib.rs", ran(&[])),
        ],
    );
    // And the nested crate is a project of its own, checked on its own changes
    f.seed("rust-checks", every_check());
    f.check_cases("rust-checks", vec![("the nested crate", "clis/assets/gen/src/lib.rs", checks(&[], &["assets-gen"]))]);
}

#[test]
fn the_wf_crate_has_a_build_target_keyed_by_the_sources_of_the_binaries_it_builds_and_other_crates_have_none() {
    // Given a workspace of the crate wf, which depends on kit, and the crate kit
    let dir = tempfile::Builder::new().prefix("wf-flow-wf-build-").tempdir().unwrap();
    let ws = dir.path().join("ws");
    let repo = repo_root();
    put_file(&ws, "nx.json", &std::fs::read_to_string(repo.join("nx.json")).unwrap());
    for file in std::fs::read_dir(repo.join("tooling/nx")).unwrap().flatten() {
        put_file(&ws, &format!("tooling/nx/{}", file.file_name().to_string_lossy()), &std::fs::read_to_string(file.path()).unwrap());
    }
    std::os::unix::fs::symlink(repo.join("node_modules"), ws.join("node_modules")).unwrap();
    put_file(&ws, "package.json", &json!({ "name": "fx-root", "private": true }).to_string());
    put_file(&ws, "pnpm-workspace.yaml", "packages:\n  - nothing/*\n");
    put_file(&ws, "clis/Cargo.toml", "[workspace]\nmembers = [\"wf\", \"kit\"]\nresolver = \"2\"\n");
    put_file(&ws, "clis/Cargo.lock", &lock(&[("kit", None, &[]), ("wf", None, &["kit"])]));
    put_file(&ws, "clis/kit/Cargo.toml", &manifest("kit", "", ""));
    put_file(&ws, "clis/kit/src/lib.rs", "pub fn one() -> u8 {\n    1\n}\n");
    put_file(&ws, "clis/wf/Cargo.toml", &manifest("wf", "kit = { path = \"../kit\" }\n", ""));
    put_file(&ws, "clis/wf/src/main.rs", "fn main() {}\n");

    // When Nx prints the project graph
    let out = std::process::Command::new(repo.join("node_modules/.bin/nx")).args(["graph", "--print"]).current_dir(&ws).env("NX_DAEMON", "false").output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let text = String::from_utf8_lossy(&out.stdout);
    let graph: Value = serde_json::from_str(&text[text.find('{').unwrap()..]).unwrap();
    let targets = |p: &str| graph["graph"]["nodes"][p]["data"]["targets"].clone();

    // Then crate-wf has `build`, a cached cargo build keyed by its sources, its dependencies' and the lockfile slice, tagged as the wf-build job
    let build = &targets("crate-wf")["build"];
    assert_eq!(build["cache"], json!(true));
    assert!(build["options"]["command"].as_str().unwrap().contains("cargo build --locked --profile deploy"), "{build}");
    let inputs = build["inputs"].to_string();
    assert!(inputs.contains("\"rustProduction\"") && inputs.contains("\"^rustProduction\"") && inputs.contains("cargo-lock-slice.ts clis/Cargo.lock wf"), "{inputs}");
    assert_eq!(build["metadata"]["job"], json!("wf-build"));
    // And the dependency crate has none
    assert!(targets("crate-kit").get("build").is_none());
}

#[test]
fn flow_uses_rejects_an_unknown_crate() {
    // Given the tool flow declares cross-workspace dependencies
    let f = Fixture::new();

    // When a declared crate is unknown, Then the graph refuses the plan and names the crate
    for (from, to, named) in [("uses = [\"helper\"]", "uses = [\"helpr\"]", "tool: [package.metadata.flow] uses names \"helpr\""), ("alpha = [\"tool-alpha\"]", "alpha = [\"tool-alfa\"]", "tool: [package.metadata.flow] groups.alpha names \"tool-alfa\"")] {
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
