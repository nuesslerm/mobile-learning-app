//! `wf check --build-cache`: no Rust compile and no target runs without its cache. Each fixture is a git work tree built on a clean one, with one
//! way around the cache added; the report names its rule, file and line.
use crate::support::{run_wf, RunOpts, RunResult};
use serde_json::{json, Value};
use std::path::Path;

const KNOWN: &str = "clis/pipeline/data/build-cache-known.json";
const SETUP_JOB: &str = ".github/actions/setup-job/action.yml";

const ROOT_CONFIG: &str = "[registries.mla]\nindex = \"sparse+https://example.invalid/index/\"\n\n[build]\nrustc-wrapper = \"sccache\"\n";
const SETUP: &str = "name: Setup job\nruns:\n  using: composite\n  steps:\n    - uses: ./.github/actions/mla-registry\n    - uses: ./.github/actions/install-compiler-cache\n    - uses: ./.github/actions/hosted-setup\n      if: ${{ inputs.wf-source != 'none' }}\n";
const WORKFLOW: &str = "name: CI\non: push\njobs:\n  checks:\n    runs-on: ubuntu-24.04\n    steps:\n      - uses: actions/checkout@11d5960a326750d5838078e36cf38b85af677262\n      - uses: ./.github/actions/setup-job\n      - run: wf run crate-tool test\n  gate:\n    runs-on: ubuntu-24.04\n    steps:\n      - run: echo done\n";
const DOCKERFILE: &str = "FROM rust:1-bookworm AS chef\nCOPY --chmod=755 clis/deploy/docker/cargo-cached.sh /usr/local/bin/cargo-cached\nRUN cargo-cached --install\nRUN --mount=type=cache,target=/usr/local/cargo/registry \\\n    cargo-cached install cargo-chef\n\nFROM chef AS builder\nRUN cargo-cached chef cook \\\n    --release\nRUN [\"cargo-cached\",\"build\",\"--release\"]\n";
const TOOL: &str = "fn main() {\n    let _ = std::process::Command::new(\"cargo\").env(\"RUSTC_WRAPPER\", \"sccache\");\n}\n";

fn put(root: &Path, rel: &str, content: &str) {
    let path = root.join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, content).unwrap();
}

/// A git work tree where every compile and task goes through its cache: the root wrapper, a setup-job that installs sccache, a workflow
/// whose checkout job uses it, a Dockerfile that compiles through the cached cargo, a cached target and a tool that keeps sccache.
fn clean_tree() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    assert!(std::process::Command::new("git").args(["init", "-q"]).current_dir(root).status().unwrap().success());
    put(root, ".cargo/config.toml", ROOT_CONFIG);
    put(root, "clis/Cargo.toml", "[workspace]\nmembers = [\"tool\"]\n");
    put(root, "clis/tool/src/main.rs", TOOL);
    put(root, SETUP_JOB, SETUP);
    put(root, ".github/workflows/ci.yml", WORKFLOW);
    put(root, "svc/Dockerfile", DOCKERFILE);
    put(root, "mise.toml", "[tools]\nnode = \"22.22.0\"\npnpm = \"11.5.2\"\n");
    put(root, "package.json", "{\n  \"packageManager\": \"pnpm@11.5.2+sha512.abc\"\n}\n");
    put(root, ".github/actions/node/action.yml", "runs:\n  steps:\n    - uses: actions/setup-node@abc\n      with:\n        node-version: 22.22.0\n");
    put(root, "nx.json", "{\n  \"targetDefaults\": {\n    \"lint\": { \"cache\": true }\n  }\n}\n");
    put(root, "scripts/build.sh", "#!/bin/sh\ncargo build --release\n");
    dir
}

fn run(root: &Path) -> (RunResult, Value) {
    let r = run_wf(&["check", "--build-cache"], &RunOpts::default().cwd(root).clean_env());
    let report = serde_json::from_str(r.stdout.trim()).unwrap_or_else(|_| panic!("a JSON report: {}{}", r.stdout, r.stderr));
    (r, report)
}

#[test]
fn a_tree_that_compiles_and_runs_every_task_through_its_cache_has_no_finding() {
    // Given a work tree whose every compile and target goes through its cache
    let dir = clean_tree();
    // When the check runs
    let (r, report) = run(dir.path());
    // Then it passes with nothing found
    assert_eq!(r.exit_code, 0, "{}{}", r.stdout, r.stderr);
    assert_eq!((report["ok"].clone(), report["findingsTotal"].clone(), report["violations"].clone()), (json!(true), json!(0), json!([])), "{report}");
}

#[test]
fn each_way_around_a_cache_is_one_finding_naming_its_rule_file_and_line() {
    let cases: &[(&str, &str, &str, u64)] = &[
        (".cargo/config.toml", "[registries.mla]\nindex = \"x\"\n", "root-wrapper", 1),
        (".cargo/config.toml", "[build]\nrustc-wrapper = \"ccache\"\n", "root-wrapper", 2),
        ("backend/svc/.cargo/config.toml", "[build]\nrustc-wrapper = \"\"\n", "wrapper-override", 2),
        ("scripts/build.sh", "#!/bin/sh\nRUSTC_WRAPPER= cargo build\n", "wrapper-override", 2),
        ("scripts/build.sh", "#!/bin/sh\nunset RUSTC_WRAPPER\ncargo build\n", "wrapper-override", 2),
        ("scripts/build.sh", "#!/bin/sh\nexport CARGO_BUILD_RUSTC_WRAPPER=ccache\n", "wrapper-override", 2),
        ("scripts/build.sh", "#!/bin/sh\ncargo build --config build.rustc-wrapper=\"\"\n", "wrapper-override", 2),
        ("clis/tool/src/main.rs", "fn main() {\n    let _ = std::process::Command::new(\"cargo\").env_remove(\"RUSTC_WRAPPER\");\n}\n", "wrapper-override", 2),
        ("clis/tool/src/main.rs", "fn main() {\n    let _ = std::process::Command::new(\"cargo\").env(\"RUSTC_WRAPPER\", \"\");\n}\n", "wrapper-override", 2),
        ("tooling/env.yml", "env:\n  RUSTC_WRAPPER: \"\"\n", "wrapper-override", 2),
        ("scripts/test.sh", "#!/bin/sh\nNX_SKIP_NX_CACHE=true nx run-many -t test\n", "target-cache-bypass", 2),
        ("scripts/test.sh", "#!/bin/sh\nnx run-many -t test --skip-nx-cache\n", "target-cache-bypass", 2),
        (".github/actions/build/action.yml", "runs:\n  steps:\n    - run: wf cache compiler -- pnpm exec nx run crate-wf:cargo-build-deploy\n", "direct-tool", 3),
        (".github/actions/build/action.yml", "runs:\n  steps:\n    - run: cd clis && cargo +stable clippy --all-targets\n", "direct-tool", 3),
        (".github/actions/build/action.yml", "runs:\n  steps:\n    - run: node_modules/.bin/vitest run\n", "direct-tool", 3),
        (".github/actions/build/action.yml", "runs:\n  steps:\n    - run: npx expo export --platform web\n", "direct-tool", 3),
        (".github/actions/node/action.yml", "runs:\n  steps:\n    - uses: actions/setup-node@abc\n      with:\n        node-version: 22 # floating\n", "tool-version", 5),
        ("package.json", "{\n  \"packageManager\": \"pnpm@11.6.0\"\n}\n", "tool-version", 2),
        ("lefthook.yml", "pre-commit:\n  jobs:\n    - name: tests\n      run: cargo test -p tool\n", "direct-tool", 4),
        (".lefthook/check.sh", "#!/bin/sh\ntsc --noEmit\n", "direct-tool", 2),
        ("libs/a/project.json", "{\n  \"targets\": {\n    \"build\": { \"cache\": false }\n  }\n}\n", "target-cache-off", 3),
        ("tooling/build-engine/plugin.ts", "export const t = { cache: true };\nt.cache = false;\n", "target-cache-off", 2),
        (".github/actions/build/action.yml", "inputs:\n  compile-cache:\n    default: \"false\"\n", "ci-compile-cache", 2),
        (".github/actions/cache/action.yml", "runs:\n  using: composite\n  steps:\n    - uses: ./.github/actions/sccache-cache\n      with:\n        driver: off\n", "ci-cache-off", 6),
        (".github/workflows/test.yml", "on:\n  workflow_call:\n    inputs:\n      cache_drivers:\n        type: string\n", "ci-cache-driver-input", 4),
        (".github/actions/cache/action.yml", "runs:\n  steps:\n    - uses: actions/cache/restore@abc\n      with:\n        key: sccache-flow-test\n", "ci-compile-archive", 5),
        (".github/actions/cache/action.yml", "runs:\n  steps:\n    - uses: actions/cache/save@abc\n      with:\n        path: ~/.cache/sccache\n", "ci-compile-archive", 5),
        ("tooling/env.yml", "env:\n  WF_BLOB_CACHE: ${{ inputs.blob && 'on' || 'off' }}\n", "ci-cache-off", 2),
        ("scripts/ci.sh", "#!/bin/sh\nexport WF_BLOB_CACHE=off\n", "ci-cache-off", 2),
        ("clis/blob-cache/data/budget.json", "{\n  \"enabled\": false\n}\n", "ci-cache-off", 2),
        (".github/workflows/e2e.yml", "name: e2e\non: push\njobs:\n  e2e:\n    runs-on: ubuntu-24.04\n    steps:\n      - uses: actions/checkout@11d5960a326750d5838078e36cf38b85af677262\n      - run: wf run crate-tool test\n", "job-without-sccache", 4),
        (".github/workflows/e2e.yml", "jobs:\n  e2e:\n    steps:\n      - uses: actions/checkout@abc\n      - uses: ./.github/actions/setup-job\n        if: ${{ inputs.setup }}\n      - run: wf run crate-tool test\n", "job-without-sccache", 2),
        (".github/workflows/e2e.yml", "jobs:\n  e2e:\n    steps:\n      - uses: actions/checkout@abc\n      - uses: ./.github/actions/install-compiler-cache\n        continue-on-error: true\n      - run: wf run crate-tool test\n", "job-without-sccache", 2),
        (".github/workflows/e2e.yml", "jobs:\n  e2e:\n    steps:\n      - uses: actions/checkout@abc\n      - run: |\n          wf run crate-tool test\n      - uses: ./.github/actions/setup-job\n", "sccache-after-build", 5),
        (".github/workflows/e2e.yml", "jobs:\n  e2e:\n    steps:\n      - uses: actions/checkout@abc\n      - uses: ./.github/actions/build-wf\n      - uses: ./.github/actions/setup-job\n", "sccache-after-build", 5),
        (SETUP_JOB, "name: Setup job\nruns:\n  using: composite\n  steps:\n    - uses: ./.github/actions/mla-registry\n", "setup-job-sccache", 1),
        (SETUP_JOB, "name: Setup job\nruns:\n  using: composite\n  steps:\n    - uses: ./.github/actions/install-compiler-cache\n      if: ${{ inputs.rust == 'true' }}\n", "setup-job-sccache", 5),
        ("svc/Dockerfile", "FROM rust:1-bookworm AS build\nWORKDIR /src\nRUN --mount=type=cache,target=/usr/local/cargo/registry \\\n    cargo build --release\n", "docker-uncached-cargo", 3),
        ("svc/Dockerfile", "FROM rust:1-bookworm\nRUN [\"cargo\",\"build\",\"--locked\"]\n", "docker-uncached-cargo", 2),
        ("svc/Dockerfile", "FROM rust:1-bookworm\nENV RUSTC_WRAPPER=sccache\nRUN [\"env\",\"/usr/local/cargo/bin/cargo\",\"build\"]\n", "docker-uncached-cargo", 3),
    ];
    for (file, content, rule, line) in cases {
        // Given a clean work tree with one way around a cache written into a file
        let dir = clean_tree();
        put(dir.path(), file, content);
        // When the check runs
        let (r, report) = run(dir.path());
        // Then it fails with that one finding, naming its rule, file and line, and says where it is and how to fix it
        assert_eq!(r.exit_code, 1, "{file} {rule}: {}{}", r.stdout, r.stderr);
        let found: Vec<(Value, Value, Value)> = report["findings"].as_array().unwrap().iter().map(|f| (f["rule"].clone(), f["file"].clone(), f["line"].clone())).collect();
        assert_eq!(found, vec![(json!(rule), json!(file), json!(line))], "{file}: {report}");
        assert!(r.stderr.contains(&format!("{file}:{line}: ")), "{file}: {}", r.stderr);
    }
}

#[test]
fn given_a_long_build_command_when_checked_then_its_cache_bypass_is_rejected() {
    let dir = clean_tree();
    let command = format!("#!/bin/sh\n{}RUSTC_WRAPPER= cargo build\n", " ".repeat(2100));
    put(dir.path(), "scripts/build.sh", &command);

    let (result, report) = run(dir.path());

    assert_eq!(result.exit_code, 1, "{report}");
    assert_eq!(report["findings"][0]["rule"], "wrapper-override");
    assert_eq!(report["findings"][0]["line"], 2);
}

#[test]
fn comments_prose_tests_and_docs_are_not_findings() {
    // Given a clean work tree with the patterns only in a comment, a sentence about the switch, a test fixture and a doc
    let dir = clean_tree();
    let root = dir.path();
    put(root, "scripts/build.sh", "#!/bin/sh\n# NX_SKIP_NX_CACHE=true was how this skipped the cache\ncargo build --release\n");
    put(root, "clis/tool/src/lib.rs", "pub fn say() {\n    eprintln!(\"the shared cache is off (WF_BLOB_CACHE=off)\");\n}\n");
    put(root, "clis/tool/tests/fixture.sh", "#!/bin/sh\nRUSTC_WRAPPER= cargo build\n");
    put(root, "lefthook.yml", "pre-commit:\n  jobs:\n    - name: cargo test of what changed\n      run: wf run --changed test && cargo --version && cargo fetch --locked\n");
    put(root, "docs/cache.md", "Never run `NX_SKIP_NX_CACHE=true nx run-many`.\n");
    // When the check runs
    let (r, report) = run(root);
    // Then nothing is found
    assert_eq!((r.exit_code, report["findingsTotal"].clone()), (0, json!(0)), "{report}{}", r.stderr);
}

#[test]
fn a_recorded_site_with_a_reason_passes_and_the_list_only_shrinks() {
    // Given a target that turns its target cache off, recorded in the known list with a reason
    let dir = clean_tree();
    let root = dir.path();
    put(root, "tooling/build-engine/plugin.ts", "export const t = { cache: true };\nt.cache = false;\n");
    put(root, KNOWN, &json!({ "known": [{ "key": "tooling/build-engine/plugin.ts|target-cache-off#1", "reason": "a live check" }] }).to_string());
    // When the check runs, Then it passes and counts the site as known
    let (r, report) = run(root);
    assert_eq!((r.exit_code, report["known"].clone()), (0, json!(1)), "{report}{}", r.stderr);

    // When the entry has no reason, Then it fails
    put(root, KNOWN, &json!({ "known": [{ "key": "tooling/build-engine/plugin.ts|target-cache-off#1", "reason": "" }] }).to_string());
    let (r, _) = run(root);
    assert_eq!(r.exit_code, 1);
    assert!(r.stderr.contains("has no reason"), "{}", r.stderr);

    // When the site is fixed while the entry stays, Then the stale entry fails
    put(root, KNOWN, &json!({ "known": [{ "key": "tooling/build-engine/plugin.ts|target-cache-off#1", "reason": "a live check" }] }).to_string());
    put(root, "tooling/build-engine/plugin.ts", "export const t = { cache: true };\n");
    let (r, _) = run(root);
    assert_eq!(r.exit_code, 1);
    assert!(r.stderr.contains("no longer occurs"), "{}", r.stderr);
}
