//! `wf check --layout`: a package's declared type, placement, dependency edges and generated regions, on throwaway repos with planted violations.
use crate::support::{run_wf, RunOpts, RunResult};
use serde_json::Value;
use std::path::Path;

const MANIFEST: &str = include_str!("../../data/package-types.json");

fn put(root: &Path, rel: &str, content: &str) {
    let path = root.join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, content).unwrap();
}

fn repo() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    put(dir.path(), "clis/pipeline/data/package-types.json", &manifest_with(serde_json::json!([])));
    dir
}

fn manifest_with(generated: Value) -> String {
    let mut manifest: Value = serde_json::from_str(MANIFEST).unwrap();
    manifest["generated"] = generated;
    // the fixtures of the other passes hold no tests: only the tests pass keeps the rings' required kinds
    for spec in manifest["types"].as_object_mut().unwrap().values_mut() {
        spec.as_object_mut().unwrap().remove("ringTests");
    }
    manifest.to_string()
}

/// A repository whose manifest keeps `ringTests`.
fn repo_with_ring_tests() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let mut manifest: Value = serde_json::from_str(MANIFEST).unwrap();
    manifest["generated"] = serde_json::json!([]);
    put(dir.path(), "clis/pipeline/data/package-types.json", &manifest.to_string());
    dir
}

fn crate_at(root: &Path, dir: &str, name: &str, ty: Option<&str>, deps: &str, files: &[&str]) {
    let arch = ty.map(|t| {
        let mut parts = t.split('+');
        let flags: String = parts.clone().skip(1).map(|flag| format!("{flag} = true\n")).collect();
        format!("[package.metadata.arch]\ntype = \"{}\"\n{flags}", parts.next().unwrap_or(t))
    }).unwrap_or_default();
    put(root, &format!("{dir}/Cargo.toml"), &format!("[package]\nname = \"{name}\"\n{arch}{deps}"));
    for file in files {
        put(root, &format!("{dir}/src/{file}"), "");
    }
}

/// A service: a core with a domain and a use-case ring, and the rs crate over it.
fn service(root: &Path) {
    crate_at(root, "backend/svc/core", "svc-core", Some("rust-service+pure"), "", &["lib.rs", "domain/mod.rs", "application/mod.rs"]);
    crate_at(root, "backend/svc/rs", "svc-rs", Some("rust-service"), "[dependencies]\nsvc-core = { path = \"../core\" }\n", &["lib.rs", "main.rs", "api/mod.rs", "infrastructure/mod.rs"]);
}

fn run(root: &Path, extra: &[&str]) -> RunResult {
    let mut args = vec!["check", "--layout"];
    args.extend(extra);
    run_wf(&args, &RunOpts::default().cwd(root).clean_env())
}

fn report(r: &RunResult) -> Value {
    serde_json::from_str(r.stdout.lines().next().unwrap_or("{}")).unwrap_or_else(|_| panic!("not JSON: {}", r.stdout))
}

fn messages(report: &Value, pass: &str) -> Vec<String> {
    report["findings"].as_array().unwrap().iter().filter(|f| f["pass"] == pass).map(|f| format!("{}: {}", f["package"].as_str().unwrap(), f["message"].as_str().unwrap())).collect()
}

#[test]
fn a_well_formed_service_passes_every_pass() {
    // Given a core and an rs crate laid out as their types say
    let dir = repo();
    service(dir.path());
    // When the layout check runs strictly
    let r = run(dir.path(), &["--strict"]);
    // Then both packages pass and nothing is reported
    assert_eq!(r.exit_code, 0, "{}", r.stderr);
    let found = report(&r);
    assert_eq!((found["packages"].as_u64(), found["typed"].as_u64(), found["passing"].as_u64()), (Some(2), Some(2), Some(2)));
    assert_eq!(found["findings"].as_array().unwrap().len(), 0);
}

#[test]
fn a_core_without_a_ring_is_reported_and_only_strict_fails() {
    // Given a core that has neither a domain nor an application ring
    let dir = repo();
    crate_at(dir.path(), "backend/svc/core", "svc-core", Some("rust-service+pure"), "", &["lib.rs"]);
    // When the check runs without and with --strict
    let report_only = run(dir.path(), &[]);
    let strict = run(dir.path(), &["--strict"]);
    // Then the placement finding names the missing ring, and only the strict run exits 1
    assert_eq!(report_only.exit_code, 0, "{}", report_only.stderr);
    assert_eq!(strict.exit_code, 1);
    let found = report(&report_only);
    assert!(messages(&found, "placement").iter().any(|m| m.contains("backend/svc/core") && m.contains("one of src/domain, src/application")), "{found}");
    assert_eq!(found["passing"], 0);
}

#[test]
fn a_directory_or_file_the_type_does_not_know_is_reported() {
    // Given an rs crate with a stray ring directory
    let dir = repo();
    service(dir.path());
    put(dir.path(), "backend/svc/rs/src/misc/mod.rs", "");
    // When the check runs
    let found = report(&run(dir.path(), &[]));
    // Then it is a placement finding on its own package
    let placement = messages(&found, "placement");
    assert!(placement.iter().any(|m| m.starts_with("backend/svc/rs:") && m.contains("src/misc is not part of type rust-service")), "{placement:?}");
}

#[test]
fn a_testkit_is_reachable_through_dev_and_optional_dependencies_only() {
    // Given a testkit, a crate that dev-depends on it, one that holds it behind a feature, and one that depends on it outright
    let dir = repo();
    let root = dir.path();
    crate_at(root, "libraries/kit", "kit", Some("rust-lib+devOnly"), "", &["lib.rs"]);
    crate_at(root, "libraries/a", "a", Some("rust-lib+pure+kernel"), "[dev-dependencies]\nkit = { path = \"../kit\" }\n", &["lib.rs"]);
    crate_at(root, "libraries/b", "b", Some("rust-lib+pure+kernel"), "[dependencies]\nkit = { path = \"../kit\", optional = true }\n", &["lib.rs"]);
    crate_at(root, "libraries/c", "c", None, "[dependencies]\nkit = { path = \"../kit\" }\n", &["lib.rs"]);
    // When the check runs
    let found = report(&run(root, &[]));
    // Then only the outright dependency is reported, even from a package with no type
    let edges = messages(&found, "edges");
    assert_eq!(edges.len(), 1, "{edges:?}");
    assert!(edges[0].starts_with("libraries/c: depends on kit (rust-lib), which is reachable only through dev-dependencies"), "{edges:?}");
}

#[test]
fn a_pure_crate_naming_an_io_crate_is_reported() {
    // Given a contract crate that depends on an HTTP client
    let dir = repo();
    crate_at(dir.path(), "libraries/wire", "wire", Some("rust-lib+pure+kernel"), "[dependencies]\nreqwest = \"0.12\"\n", &["lib.rs"]);
    // When the check runs
    let found = report(&run(dir.path(), &[]));
    // Then the dependency is reported
    assert!(messages(&found, "edges").iter().any(|m| m.contains("a pure type depends on the I/O crate reqwest")), "{found}");
}

#[test]
fn a_package_with_no_type_or_an_unknown_one_is_not_listed() {
    // Given a package that declares nothing and one that declares a type the manifest lacks
    let dir = repo();
    crate_at(dir.path(), "clis/plain", "plain", None, "", &["lib.rs"]);
    crate_at(dir.path(), "clis/odd", "odd", Some("rust-wizard"), "", &["lib.rs"]);
    put(dir.path(), "frontend/libraries/lib/package.json", "{\"name\":\"@lib/lib\"}");
    // When the check runs strictly
    let r = run(dir.path(), &["--strict"]);
    // Then each is a membership finding and none counts as typed
    assert_eq!(r.exit_code, 1);
    let found = report(&r);
    assert_eq!(found["typed"], 0);
    let membership = messages(&found, "membership");
    assert!(membership.iter().any(|m| m.starts_with("clis/plain: declares no type")), "{membership:?}");
    assert!(membership.iter().any(|m| m.starts_with("clis/odd: type rust-wizard is not in")), "{membership:?}");
    assert!(membership.iter().any(|m| m.starts_with("frontend/libraries/lib: declares no type")), "{membership:?}");
}

fn feature(root: &Path, dir: &str, name: &str, deps: &str, rings: &[&str]) {
    put(root, &format!("{dir}/package.json"), &format!("{{\"name\":\"{name}\",\"arch\":{{\"type\":\"ts-feature\"}},\"dependencies\":{{{deps}}}}}"));
    put(root, &format!("{dir}/src/index.ts"), "");
    for ring in rings {
        put(root, &format!("{dir}/src/{ring}/index.ts"), "");
    }
}

/// A TypeScript library with a core ring whose tests sit in `core/__tests__`, and one more `tests/` folder beside `src` when asked.
fn library(root: &Path, dir: &str, loose_tests: bool) {
    put(root, &format!("{dir}/package.json"), "{\"name\":\"@lib/tidy\",\"arch\":{\"type\":\"ts-lib\"}}");
    put(root, &format!("{dir}/src/index.ts"), "");
    put(root, &format!("{dir}/src/core/rule.ts"), "");
    put(root, &format!("{dir}/src/core/__tests__/rule.test.ts"), "");
    if loose_tests {
        put(root, &format!("{dir}/src/tests/rule.test.ts"), "");
    }
}

#[test]
fn a_test_file_beside_the_rings_instead_of_inside_one_is_a_placement_finding() {
    // Given a library whose tests sit in its core ring, and one with a tests folder next to its rings
    let dir = repo();
    let root = dir.path();
    library(root, "frontend/libraries/tidy", false);
    library(root, "frontend/libraries/loose", true);
    // When the check runs
    let found = report(&run(root, &[]));
    // Then only the library with the loose folder is reported, and the finding names the folder
    let placement = messages(&found, "placement");
    assert!(placement.iter().any(|m| m.starts_with("frontend/libraries/loose:") && m.contains("tests is not part of type ts-lib")), "{placement:?}");
    assert!(!placement.iter().any(|m| m.starts_with("frontend/libraries/tidy:")), "{placement:?}");
}

fn tested_lib(root: &Path, dir: &str, with_test: bool) {
    put(root, &format!("{dir}/package.json"), "{\"name\":\"@lib/rings\",\"arch\":{\"type\":\"ts-lib\"}}");
    put(root, &format!("{dir}/src/index.ts"), "");
    put(root, &format!("{dir}/src/core/rule.ts"), "");
    put(root, &format!("{dir}/src/adapters/store.ts"), "");
    if with_test {
        put(root, &format!("{dir}/src/core/__tests__/rule.test.ts"), "");
    }
}

#[test]
fn a_ring_with_no_test_of_the_kind_its_type_requires_is_a_tests_finding() {
    // Given a library whose core has its unit test and one whose core has none, both with an adapters ring that holds no contract test
    let dir = repo_with_ring_tests();
    let root = dir.path();
    tested_lib(root, "frontend/libraries/covered", true);
    tested_lib(root, "frontend/libraries/bare", false);
    // When the check runs
    let found = report(&run(root, &[]));
    // Then each ring without its kind of test is named, and the ring that has one is not
    let tests = messages(&found, "tests");
    assert!(tests.iter().any(|m| m.starts_with("frontend/libraries/bare:") && m.contains("ring core has no unit test")), "{tests:?}");
    assert!(tests.iter().any(|m| m.starts_with("frontend/libraries/covered:") && m.contains("ring adapters has no contract test")), "{tests:?}");
    assert!(!tests.iter().any(|m| m.starts_with("frontend/libraries/covered:") && m.contains("ring core")), "{tests:?}");
}

#[test]
fn given_atomic_design_system_rings_when_checked_then_uncovered_atoms_are_rejected_without_rejecting_the_shape() {
    let dir = repo_with_ring_tests();
    let root = dir.path();
    let base = "frontend/libraries/design-system";
    put(root, &format!("{base}/package.json"), r#"{"name":"@lib/design-system","arch":{"type":"ts-design-system"}}"#);
    put(root, &format!("{base}/src/index.ts"), "");
    put(root, &format!("{base}/src/atoms/text.tsx"), "");
    put(root, &format!("{base}/src/molecules/tabs.flow.test.tsx"), "");
    put(root, &format!("{base}/src/organisms/header.flow.test.tsx"), "");

    let found = report(&run(root, &[]));

    assert!(messages(&found, "placement").is_empty(), "{found}");
    assert_eq!(messages(&found, "tests"), [format!("{base}: ring atoms has no flow test")]);
    put(root, &format!("{base}/src/atoms/text.flow.test.tsx"), "");
    assert!(messages(&report(&run(root, &[])), "tests").is_empty());
}

const RINGS: [&str; 5] = ["domain", "state", "ui", "di", "routes"];

#[test]
fn a_feature_with_no_ring_or_depending_on_another_feature_is_reported() {
    // Given one complete feature, and one with no ring at all that depends on the first
    let dir = repo();
    let root = dir.path();
    feature(root, "frontend/app/features/alpha", "@feature/alpha", "", &RINGS);
    feature(root, "frontend/app/features/beta", "@feature/beta", "\"@feature/alpha\":\"workspace:*\"", &[]);
    // When the check runs
    let found = report(&run(root, &[]));
    // Then the missing rings and the feature-to-feature edge are reported against the second
    let all: Vec<String> = found["findings"].as_array().unwrap().iter().map(|f| format!("{}: {}", f["package"].as_str().unwrap(), f["message"].as_str().unwrap())).collect();
    assert!(all.iter().any(|m| m.starts_with("frontend/app/features/beta:") && m.contains("requires one of src/domain, src/data, src/state, src/ui, src/di, src/routes")), "{all:?}");
    assert!(all.iter().any(|m| m.starts_with("frontend/app/features/beta: depends on @feature/alpha (ts-feature)")), "{all:?}");
    assert_eq!(all.iter().filter(|m| m.starts_with("frontend/app/features/alpha")).count(), 0, "{all:?}");
}

#[test]
fn an_in_app_feature_is_a_project_with_an_arch_key_and_its_widgets_are_allowed() {
    // Given an in-app feature whose project.json declares a widget directory, and one with a stray directory
    let dir = repo();
    let root = dir.path();
    for (name, extra) in [("good", ",\"widgets\":[\"editor\"]"), ("bad", "")] {
        let base = format!("frontend/app/features/{name}");
        put(root, &format!("{base}/project.json"), &format!("{{\"name\":\"feature-{name}\",\"arch\":{{\"type\":\"ts-feature\"{extra}}}}}"));
        put(root, &format!("{base}/index.ts"), "");
        for ring in RINGS {
            put(root, &format!("{base}/{ring}/index.ts"), "");
        }
        put(root, &format!("{base}/editor/index.ts"), "");
    }
    // When the check runs
    let found = report(&run(root, &[]));
    // Then only the feature that did not declare the widget is reported
    let placement = messages(&found, "placement");
    assert_eq!(placement.len(), 1, "{placement:?}");
    assert!(placement[0].starts_with("frontend/app/features/bad: editor is not part of type ts-feature"), "{placement:?}");
}

#[test]
fn a_generated_region_that_no_longer_matches_its_generator_is_drift() {
    // Given a manifest that declares a generated region of two files, one fresh and one stale
    let dir = repo();
    let root = dir.path();
    let mut manifest: Value = serde_json::from_str(MANIFEST).unwrap();
    let names: String = manifest["types"].as_object().unwrap().keys().map(|k| format!("- {k}\n")).collect();
    manifest["generated"] = serde_json::json!([{ "file": "docs/fresh.md", "region": "types" }, { "file": "docs/stale.md", "region": "types" }, { "file": "docs/bare.md", "region": "types" }]);
    put(root, "clis/pipeline/data/package-types.json", &manifest.to_string());
    put(root, "docs/fresh.md", &format!("# t\n<!-- BEGIN generated:types -->\n{names}<!-- END generated:types -->\n"));
    put(root, "docs/stale.md", "<!-- BEGIN generated:types -->\n- rust-core\n<!-- END generated:types -->\n");
    put(root, "docs/bare.md", "no markers\n");
    // When the check runs
    let found = report(&run(root, &[]));
    // Then the stale and the unmarked file are drift, the fresh one is not
    let drift = messages(&found, "drift");
    assert_eq!(drift.len(), 2, "{drift:?}");
    assert!(drift.iter().any(|m| m.starts_with("docs/stale.md: region types is stale")), "{drift:?}");
    assert!(drift.iter().any(|m| m.starts_with("docs/bare.md: region types has no BEGIN/END")), "{drift:?}");
}

const LS_REGION: &str = "# BEGIN generated:ls-lint\n# END generated:ls-lint\n";

fn ls_repo() -> tempfile::TempDir {
    let dir = repo();
    put(dir.path(), "clis/pipeline/data/package-types.json", &manifest_with(serde_json::json!([{ "file": ".ls-lint.yml", "region": "ls-lint" }])));
    put(dir.path(), ".ls-lint.yml", &format!("ls:\n  {}  hand/written:\n    .rs: snake_case\n", LS_REGION.replace('\n', "\n  ").trim_end()));
    dir
}

fn ls_lint(root: &Path) -> String {
    std::fs::read_to_string(root.join(".ls-lint.yml")).unwrap()
}

#[test]
fn the_ls_lint_keys_of_every_typed_package_come_from_the_manifest() {
    // Given a service, a contract crate and two flat adapters, and a stale generated region
    let dir = ls_repo();
    let root = dir.path();
    service(root);
    crate_at(root, "libraries/wire", "wire", Some("rust-lib+pure+kernel"), "", &["lib.rs", "domain/mod.rs"]);
    crate_at(root, "backend/svc/group-x", "group-x", Some("rust-lib+io"), "", &["lib.rs", "infrastructure/mod.rs"]);
    crate_at(root, "backend/svc/group-y", "group-y", Some("rust-lib+io"), "", &["lib.rs", "infrastructure/mod.rs"]);
    // When the check reports and then rewrites the region
    let before = report(&run(root, &[]));
    run(root, &["--write"]);
    let text = ls_lint(root);
    let after = report(&run(root, &["--strict"]));
    // Then the stale region was drift, each package got keys of its type, and the hand-written key stayed
    assert_eq!(messages(&before, "drift").len(), 1, "{before}");
    assert!(text.contains("  backend/svc/core/src:\n    .dir: regex:(src|domain|application|infrastructure|api|testing)\n    .rs: regex:(lib|main|compose|ports|testing)\n"), "{text}");
    assert!(text.contains("  backend/svc/rs/src/*/*:\n    .dir: snake_case"), "{text}");
    assert!(text.contains("  libraries/wire/src:\n    .dir: regex:(src|domain|application|infrastructure|testing|bin)"), "{text}");
    for group in ["group-x", "group-y"] {
        assert!(text.contains(&format!("  backend/svc/{group}/src:\n    .dir: regex:(src|domain|application|infrastructure|testing|bin)\n    .rs: regex:(lib|testing)\n")), "{text}");
    }
    assert!(text.contains("  hand/written:\n    .rs: snake_case\n"), "{text}");
    assert_eq!(after["findings"].as_array().unwrap().len(), 0, "{after}");
}

#[test]
fn a_package_added_without_regenerating_is_ls_lint_drift() {
    // Given a region generated for one service, then a second typed package added
    let dir = ls_repo();
    let root = dir.path();
    service(root);
    run(root, &["--write"]);
    crate_at(root, "libraries/wire", "wire", Some("rust-lib+pure+kernel"), "", &["lib.rs"]);
    // When the check runs strictly
    let r = run(root, &["--strict"]);
    // Then the stale region fails the run and names the command that fixes it
    assert_eq!(r.exit_code, 1);
    let drift = messages(&report(&r), "drift");
    assert!(drift.iter().any(|m| m.starts_with(".ls-lint.yml: region ls-lint is stale") && m.contains("--write")), "{drift:?}");
}

#[test]
fn a_hand_edited_generated_key_is_overwritten_not_kept() {
    // Given a generated region that someone loosened by hand
    let dir = ls_repo();
    let root = dir.path();
    service(root);
    run(root, &["--write"]);
    std::fs::write(root.join(".ls-lint.yml"), ls_lint(root).replace(".rs: regex:(lib|main|compose|ports|testing)", ".rs: snake_case")).unwrap();
    // When the check runs and then rewrites
    let stale = messages(&report(&run(root, &[])), "drift");
    run(root, &["--write"]);
    // Then the loosening was drift and the rewrite restores the manifest's rule
    assert_eq!(stale.len(), 1, "{stale:?}");
    assert!(ls_lint(root).contains(".rs: regex:(lib|main|compose|ports|testing)"));
}

#[test]
fn a_key_is_generated_only_for_a_directory_the_package_has() {
    // Given two testkits, one with a src/bin directory and one without
    let dir = ls_repo();
    let root = dir.path();
    crate_at(root, "libraries/kit-a", "kit-a", Some("rust-lib+devOnly"), "", &["lib.rs", "bin/tool.rs"]);
    crate_at(root, "libraries/kit-b", "kit-b", Some("rust-lib+devOnly"), "", &["lib.rs"]);
    // When the region is generated
    run(root, &["--write"]);
    // Then only the first gets a src/bin key, so no key names a path that does not exist
    let text = ls_lint(root);
    assert!(text.contains("  libraries/kit-a/src/bin:\n    .dir: kebab-case"), "{text}");
    assert!(text.contains("  libraries/kit-b/src:\n"), "{text}");
    assert!(!text.contains("libraries/kit-b/src/bin"), "{text}");
}

fn git(root: &Path, args: &[&str]) {
    let out = crate::support::git_command().args(["-c", "user.email=t@t", "-c", "user.name=t", "-c", "commit.gpgsign=false"]).args(args).current_dir(root).output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
}

fn known_entries(root: &Path) -> Vec<Value> {
    let doc: Value = serde_json::from_str(&std::fs::read_to_string(root.join("clis/pipeline/data/layout-known.json")).unwrap()).unwrap();
    doc["known"].as_array().unwrap().clone()
}

#[test]
fn a_known_finding_passes_strictly_and_a_new_one_fails() {
    // Given an untyped crate recorded in the known file
    let dir = repo();
    let root = dir.path();
    crate_at(root, "libraries/old", "old", None, "", &["lib.rs"]);
    assert_eq!(run(root, &["--write-known"]).exit_code, 0);
    // When the check runs strictly, then plants a second untyped crate and runs again
    let before = run(root, &["--strict"]);
    crate_at(root, "libraries/fresh", "fresh", None, "", &["lib.rs"]);
    let after = run(root, &["--strict"]);
    // Then the known one is counted and passes, and the planted one fails the gate by name
    assert_eq!(before.exit_code, 0, "{}", before.stderr);
    assert_eq!((report(&before)["known"].as_u64(), report(&before)["new"].as_u64()), (Some(1), Some(0)));
    assert_eq!(after.exit_code, 1);
    assert!(messages(&report(&after), "membership").iter().any(|m| m.starts_with("libraries/fresh:")), "{}", after.stdout);
}

#[test]
fn a_known_entry_that_no_longer_occurs_must_be_removed() {
    // Given a known untyped crate that then opts into a type
    let dir = repo();
    let root = dir.path();
    crate_at(root, "libraries/old", "old", None, "", &["lib.rs"]);
    run(root, &["--write-known"]);
    crate_at(root, "libraries/old", "old", Some("rust-lib+pure+kernel"), "", &["lib.rs", "domain/mod.rs"]);
    // When the check runs strictly
    let r = run(root, &["--strict"]);
    // Then the stale entry is a finding, and rewriting the known file empties it
    assert_eq!(r.exit_code, 1);
    assert!(messages(&report(&r), "known").iter().any(|m| m.contains("no longer occurs")), "{}", r.stdout);
    run(root, &["--write-known"]);
    assert_eq!(known_entries(root).len(), 0);
    assert_eq!(run(root, &["--strict"]).exit_code, 0);
}

#[test]
fn a_new_kind_of_finding_is_recorded_once_and_then_only_shrinks() {
    // Given a committed known file that has only a membership entry, so the tests pass is new at HEAD
    let dir = repo();
    let root = dir.path();
    crate_at(root, "libraries/old", "old", None, "", &["lib.rs"]);
    run(root, &["--write-known"]);
    git(root, &["init", "-q"]);
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "-m", "base"]);
    // When a typed library with no test is added and the known file is regenerated, Then the commit that introduces the kind may record it
    put(root, "frontend/libraries/bare/package.json", "{\"name\":\"@lib/bare\",\"arch\":{\"type\":\"ts-lib\"}}");
    put(root, "frontend/libraries/bare/src/index.ts", "");
    put(root, "frontend/libraries/bare/src/core/rule.ts", "");
    let mut manifest: Value = serde_json::from_str(MANIFEST).unwrap();
    manifest["generated"] = serde_json::json!([]);
    put(root, "clis/pipeline/data/package-types.json", &manifest.to_string());
    run(root, &["--write-known"]);
    assert_eq!(run(root, &["--strict"]).exit_code, 0);
    // When that is committed and another ring without a test appears, Then the second addition is refused
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "-m", "baseline"]);
    put(root, "frontend/libraries/bare/src/adapters/store.ts", "");
    run(root, &["--write-known"]);
    let r = run(root, &["--strict"]);
    assert_eq!(r.exit_code, 1);
    assert!(messages(&report(&r), "known").iter().any(|m| m.starts_with("frontend/libraries/bare:") && m.contains("only shrinks")), "{}", r.stdout);
}

#[test]
fn an_entry_added_to_the_known_file_since_the_last_commit_fails() {
    // Given a committed known file with one entry, and a second untyped crate added afterwards
    let dir = repo();
    let root = dir.path();
    crate_at(root, "libraries/old", "old", None, "", &["lib.rs"]);
    run(root, &["--write-known"]);
    git(root, &["init", "-q"]);
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "-m", "base"]);
    crate_at(root, "libraries/fresh", "fresh", None, "", &["lib.rs"]);
    // When the known file is regenerated to swallow it
    run(root, &["--write-known"]);
    let r = run(root, &["--strict"]);
    // Then the check refuses the growth
    assert_eq!(r.exit_code, 1);
    assert!(messages(&report(&r), "known").iter().any(|m| m.starts_with("libraries/fresh:") && m.contains("only shrinks")), "{}", r.stdout);
}

#[test]
fn a_known_entry_without_a_reason_fails() {
    // Given a known file whose entry has an empty reason
    let dir = repo();
    let root = dir.path();
    crate_at(root, "libraries/old", "old", None, "", &["lib.rs"]);
    run(root, &["--write-known"]);
    let path = root.join("clis/pipeline/data/layout-known.json");
    std::fs::write(&path, std::fs::read_to_string(&path).unwrap().replace("not yet typed: opts in with its section H item", "")).unwrap();
    // When the check runs strictly
    let r = run(root, &["--strict"]);
    // Then the entry is reported as lacking a reason
    assert_eq!(r.exit_code, 1);
    assert!(messages(&report(&r), "known").iter().any(|m| m.contains("has no reason")), "{}", r.stdout);
}

#[test]
fn a_known_missing_required_file_is_recorded_and_a_planted_one_fails() {
    // Given a rs crate missing main.rs that is recorded as known, then a core missing lib.rs planted
    let dir = repo();
    let root = dir.path();
    crate_at(root, "backend/svc/rs", "svc-rs", Some("rust-service"), "", &["lib.rs", "api/mod.rs", "infrastructure/mod.rs"]);
    run(root, &["--write-known"]);
    let known = run(root, &["--strict"]);
    crate_at(root, "backend/svc/core", "svc-core", Some("rust-service+pure"), "", &["domain/mod.rs"]);
    // When the check runs strictly again
    let planted = run(root, &["--strict"]);
    // Then only the planted missing lib.rs fails
    assert_eq!(known.exit_code, 0, "{}", known.stderr);
    assert_eq!(planted.exit_code, 1);
    let found = report(&planted);
    assert!(messages(&found, "placement").iter().any(|m| m.starts_with("backend/svc/core:") && m.contains("requires src/lib.rs")), "{found}");
    assert!(!messages(&found, "placement").iter().any(|m| m.starts_with("backend/svc/rs:")), "{found}");
}

const MAP_FILE: &str = "frontend/app/features/feature-map.cts";
const MAP_REGION: &str = "// BEGIN generated:feature-map\n// END generated:feature-map\n";

fn map_repo() -> tempfile::TempDir {
    let dir = repo();
    let root = dir.path();
    let entries = serde_json::json!([
        { "file": MAP_FILE, "region": "feature-map", "scope": "frontend/app/features" },
        { "file": "frontend/kit/presets.cjs", "region": "rings" },
    ]);
    put(root, "clis/pipeline/data/package-types.json", &manifest_with(entries));
    put(root, MAP_FILE, MAP_REGION);
    put(root, "frontend/kit/presets.cjs", "// BEGIN generated:rings\n// END generated:rings\n");
    dir
}

fn in_app_feature(root: &Path, name: &str, arch: &str) {
    let base = format!("frontend/app/features/{name}");
    put(root, &format!("{base}/project.json"), &format!("{{\"name\":\"feature-{name}\",\"arch\":{arch}}}"));
    put(root, &format!("{base}/index.ts"), "");
    for ring in RINGS {
        put(root, &format!("{base}/{ring}/index.ts"), "");
    }
}

fn read(root: &Path, rel: &str) -> String {
    std::fs::read_to_string(root.join(rel)).unwrap()
}

#[test]
fn the_feature_map_lists_in_app_features_and_the_packages_that_lint_themselves() {
    // Given an in-app feature with a widget and a sub-feature, one with a hyphenated name, and a feature package
    let dir = map_repo();
    let root = dir.path();
    in_app_feature(root, "alpha", "{\"type\":\"ts-feature\",\"widgets\":[\"editor\"],\"subFeatures\":[\"plan\"]}");
    in_app_feature(root, "beta-two", "{\"type\":\"ts-feature\"}");
    feature(root, "frontend/app/features/gamma", "@feature/gamma", "", &RINGS);
    // When the layout check writes the generated regions
    run(root, &["--write"]);
    // Then the in-app features carry their options, the package is only listed for the lint ignores
    let map = read(root, MAP_FILE);
    assert!(map.contains("  alpha: { type: 'ts-feature', widgets: ['editor'], subFeatures: ['plan'] },\n"), "{map}");
    assert!(map.contains("  'beta-two': { type: 'ts-feature' },\n"), "{map}");
    assert!(map.contains("const PACKAGES = ['gamma'];\n"), "{map}");
    assert!(!map.contains("gamma: {"), "{map}");
    assert_eq!(messages(&report(&run(root, &[])), "drift"), Vec::<String>::new());
}

#[test]
fn a_new_feature_directory_is_drift_until_the_map_is_regenerated() {
    // Given a feature map that was generated for one feature
    let dir = map_repo();
    let root = dir.path();
    in_app_feature(root, "alpha", "{\"type\":\"ts-feature\"}");
    run(root, &["--write"]);
    // When a second in-app feature directory appears
    in_app_feature(root, "delta", "{\"type\":\"ts-feature\"}");
    let stale = report(&run(root, &["--strict"]));
    // Then the check names the stale map, and regenerating adds the feature to the cruised list
    assert!(messages(&stale, "drift").iter().any(|m| m.starts_with(&format!("{MAP_FILE}: region feature-map is stale"))), "{stale}");
    run(root, &["--write"]);
    assert!(read(root, MAP_FILE).contains("  delta: { type: 'ts-feature' },\n"));
    assert_eq!(run(root, &["--strict"]).exit_code, 0);
}

#[test]
fn a_hand_edited_ring_edge_is_overwritten_from_the_manifest() {
    // Given a presets file whose ring region was edited by hand to let routes import domain
    let dir = map_repo();
    let root = dir.path();
    run(root, &["--write"]);
    let edited = read(root, "frontend/kit/presets.cjs").replace("routes: ['di', 'ui']", "routes: ['di', 'ui', 'domain']");
    put(root, "frontend/kit/presets.cjs", &edited);
    // When the check runs, and then writes
    let drift = report(&run(root, &[]));
    run(root, &["--write"]);
    // Then the edit is drift and the written region has the manifest's edges and no testing ring
    assert!(messages(&drift, "drift").iter().any(|m| m.starts_with("frontend/kit/presets.cjs: region rings is stale")), "{drift}");
    let rings = read(root, "frontend/kit/presets.cjs");
    assert!(rings.contains("'ts-feature': { domain: [], data: ['domain'], state: ['domain'], ui: ['domain', 'state'], di: ['domain', 'data', 'state'], routes: ['di', 'ui'] },"), "{rings}");
    assert!(rings.contains("'ts-lib': { ports: [], core: ['ports'], adapters: ['core', 'ports'], ui: ['core', 'ports'] },"), "{rings}");
    assert!(!rings.contains("testing"), "{rings}");
}

fn dep(path: &str, name: &str) -> String {
    format!("{name} = {{ path = \"{path}\" }}\n")
}

#[test]
fn a_pure_package_naming_a_library_is_reported_and_a_cli_crate_naming_one_is_not() {
    // Given an adapter library, a pure core and a pure group that depend on it, and a cli crate and an rs crate that do
    let dir = repo();
    let root = dir.path();
    crate_at(root, "libraries/kit", "kit", Some("rust-lib+io+noConsumerDeps"), "", &["lib.rs"]);
    crate_at(root, "backend/s/core", "s-core", Some("rust-service+pure"), &format!("[dependencies]\n{}", dep("../../../libraries/kit", "kit")), &["lib.rs", "domain/mod.rs"]);
    crate_at(root, "backend/s/group-a", "group-a", Some("rust-lib+pure"), &format!("[dependencies]\n{}", dep("../../../libraries/kit", "kit")), &["lib.rs"]);
    crate_at(root, "clis/tool", "tool", Some("rust-cli"), &format!("[dependencies]\n{}", dep("../../libraries/kit", "kit")), &["main.rs"]);
    crate_at(root, "backend/s/rs", "s-rs", Some("rust-service"), &format!("[dependencies]\n{}", dep("../../../libraries/kit", "kit")), &["lib.rs", "main.rs", "api/mod.rs", "infrastructure/mod.rs"]);
    // When the check runs
    let edges = messages(&report(&run(root, &[])), "edges");
    // Then only the core and the group are named, as pure packages that do I/O through the library
    assert_eq!(edges.len(), 2, "{edges:?}");
    assert!(edges.iter().all(|e| e.contains("a pure package depends on kit (rust-lib), which does I/O")), "{edges:?}");
}

#[test]
fn a_library_dev_depending_on_its_consumer_is_reported_and_a_contract_below_it_is_not() {
    // Given a library, a contract below it, a cli crate that consumes it, and the library's dev-dependencies on the consumer and on the contract
    let dir = repo();
    let root = dir.path();
    crate_at(root, "libraries/proto", "proto", Some("rust-lib+pure+kernel"), "", &["lib.rs"]);
    crate_at(root, "libraries/kit", "kit", Some("rust-lib+io+noConsumerDeps"), &format!("[dependencies]\n{}[dev-dependencies]\n{}{}", dep("../proto", "proto"), dep("../../clis/tool", "tool"), dep("../proto", "proto")), &["lib.rs"]);
    crate_at(root, "clis/tool", "tool", Some("rust-cli"), &format!("[dependencies]\n{}", dep("../../libraries/kit", "kit")), &["main.rs"]);
    // When the check runs
    let edges = messages(&report(&run(root, &[])), "edges");
    // Then the consumer is the one finding, and the contract below the library passes
    assert!(edges.iter().any(|e| e == "libraries/kit: depends on tool, which consumes it"), "{edges:?}");
    assert!(edges.iter().all(|e| !e.contains("proto")), "{edges:?}");
}

#[test]
fn a_testkit_named_as_a_normal_dependency_by_a_cli_crate_is_reported_and_as_a_dev_dependency_is_not() {
    // Given a testkit, a cli crate that dev-depends on it and another that names it outright
    let dir = repo();
    let root = dir.path();
    crate_at(root, "clis/kit", "kit", Some("rust-lib+devOnly"), "", &["lib.rs"]);
    crate_at(root, "clis/a", "a", Some("rust-cli"), &format!("[dev-dependencies]\n{}", dep("../kit", "kit")), &["main.rs"]);
    crate_at(root, "clis/b", "b", Some("rust-cli"), &format!("[dependencies]\n{}", dep("../kit", "kit")), &["main.rs"]);
    // When the check runs
    let edges = messages(&report(&run(root, &[])), "edges");
    // Then only the outright dependency is reported
    assert_eq!(edges.len(), 1, "{edges:?}");
    assert!(edges[0].starts_with("clis/b: depends on kit (rust-lib), which is reachable only through dev-dependencies"), "{edges:?}");
}

#[test]
fn the_shape_table_lists_every_type_of_the_manifest_and_follows_an_edit_of_it() {
    // Given a doc with an empty shape-table region and a manifest that declares it
    let dir = repo();
    let root = dir.path();
    let doc = "docs/shapes.md";
    let mut manifest: Value = serde_json::from_str(MANIFEST).unwrap();
    manifest["generated"] = serde_json::json!([{ "file": doc, "region": "shape-table" }]);
    put(root, "clis/pipeline/data/package-types.json", &manifest.to_string());
    put(root, doc, "# shapes\n<!-- BEGIN generated:shape-table -->\n<!-- END generated:shape-table -->\n");
    // When the check runs, it reports drift, and --write regenerates the table
    assert_eq!(messages(&report(&run(root, &[])), "drift").len(), 1);
    run(root, &["--write"]);
    let table = read(root, doc);
    // Then every type is a row, and a second run finds no drift
    for ty in manifest["types"].as_object().unwrap().keys() {
        assert!(table.contains(&format!("| `{ty}` |")), "{ty} missing: {table}");
    }
    assert!(table.contains("| `rust-service` | rust | no | domain; application -> domain; infrastructure -> application, domain; api -> application, domain; testing -> domain, application |"), "{table}");
    assert!(messages(&report(&run(root, &[])), "drift").is_empty());
    // And when a type's forbidden directory is added in the manifest, the doc is stale until regenerated
    manifest["types"]["rust-cli"]["forbiddenDirs"] = serde_json::json!(["planted_dir"]);
    put(root, "clis/pipeline/data/package-types.json", &manifest.to_string());
    assert_eq!(messages(&report(&run(root, &[])), "drift").len(), 1);
    run(root, &["--write"]);
    assert!(read(root, doc).contains("`planted_dir`"));
}

#[test]
fn a_layer_scoped_feature_with_a_ring_that_has_no_lint_target_is_reported() {
    // Given a layer-scoped in-app feature whose ui ring has a lint target and whose domain ring has none
    let dir = repo();
    let root = dir.path();
    let base = "frontend/app/features/scoped";
    put(root, &format!("{base}/project.json"), &serde_json::json!({
        "name": "feature-scoped",
        "arch": { "type": "ts-feature" },
        "metadata": { "layerChecks": { "sharedInputs": "unitShared" } },
        "targets": { "lint:ui": { "inputs": ["{projectRoot}/ui/**/*"] } }
    }).to_string());
    put(root, &format!("{base}/index.ts"), "");
    for ring in RINGS {
        put(root, &format!("{base}/{ring}/index.ts"), "");
    }
    for ring in ["state", "di", "routes"] {
        let path = format!("{base}/project.json");
        let mut project: Value = serde_json::from_str(&std::fs::read_to_string(root.join(&path)).unwrap()).unwrap();
        project["targets"][format!("lint:{ring}")] = serde_json::json!({ "inputs": [format!("{{projectRoot}}/{ring}/**/*")] });
        put(root, &path, &project.to_string());
    }

    // When the layout check runs
    let found = report(&run(root, &[]));

    // Then only the ring without a lint target reading its own directory is reported
    assert_eq!(messages(&found, "layers"), [format!("{base}: ring domain has no lint:domain target reading {{projectRoot}}/domain/**/*")]);
}

#[test]
fn the_test_table_names_every_ring_of_the_feature_and_service_types() {
    // Given the rings the package types declare for TypeScript features and Rust cores and services
    let manifest: Value = serde_json::from_str(MANIFEST).unwrap();
    let doc = include_str!("../../../../docs/solutions/architecture/hexagonal-architecture-by-package-type.md");
    let section = doc.split("### The smallest set per ring, and when it runs").nth(1).and_then(|rest| rest.split("\n### ").next().or(Some(rest))).unwrap().split("\n## ").next().unwrap();

    // When each ring other than the doubles is looked up in the table
    let mut missing = Vec::new();
    for ty in ["ts-feature", "ts-lib", "rust-service", "rust-lib", "rust-cli"] {
        for ring in manifest["types"][ty]["rings"].as_object().unwrap().keys().filter(|ring| *ring != "testing") {
            if !section.contains(&format!("| {ring} |")) {
                missing.push(format!("{ty}/{ring}"));
            }
        }
    }

    // Then none is missing, so a new ring cannot ship without its smallest test set
    assert!(missing.is_empty(), "rings with no row in the smallest-set table: {missing:?}");
}

#[test]
fn a_cli_keeps_its_rust_files_in_a_ring_or_the_root_files_its_type_lists() {
    // Given a hexagonal CLI with a verb file and a folder of modules beside its rings, a binary folder and a root test double
    let dir = repo();
    crate_at(dir.path(), "clis/tool", "tool", Some("rust-cli"), "", &["main.rs", "testing.rs", "domain/mod.rs", "infrastructure/mod.rs", "bin/tool.rs", "run_verb.rs", "helpers/mod.rs"]);
    // When the check runs
    let found = report(&run(dir.path(), &[]));
    // Then only the verb file and the helper folder are content findings
    let content = messages(&found, "content");
    assert_eq!(content.len(), 2, "{content:?}");
    assert!(content.iter().any(|m| m.contains("src/run_verb.rs")) && content.iter().any(|m| m.contains("src/helpers")), "{content:?}");
}

#[test]
fn the_ring_content_of_a_type_is_rendered_into_the_ast_grep_rule_and_a_stale_body_is_drift() {
    // Given a rule file whose generated body is empty and a manifest that bans tokio in a domain
    let dir = tempfile::tempdir().unwrap();
    let mut manifest: Value = serde_json::from_str(MANIFEST).unwrap();
    manifest["generated"] = serde_json::json!([{ "file": "backend/arch-rules/x.yml", "region": "ast-grep-forbid", "ring": "domain" }]);
    manifest["types"]["rust-lib"]["ringContent"]["rings"]["domain"]["forbidUse"] = serde_json::json!(["tokio"]);
    put(dir.path(), "clis/pipeline/data/package-types.json", &manifest.to_string());
    put(dir.path(), "backend/arch-rules/x.yml", "id: x\n# BEGIN generated:ast-grep-forbid\n# END generated:ast-grep-forbid\n");
    // When the check runs plain and then with --write
    let stale = report(&run(dir.path(), &[]));
    run(dir.path(), &["--write"]);
    let written = std::fs::read_to_string(dir.path().join("backend/arch-rules/x.yml")).unwrap();
    // Then the empty body is drift, and the written one names tokio in every spelling the rule matches
    assert!(messages(&stale, "drift").iter().any(|m| m.contains("ast-grep-forbid")), "{stale}");
    assert!(written.contains("regex: '^tokio::'") && written.contains("regex: '^tokio$'"), "{written}");
}

fn planted_feature(root: &Path, base: &str, targets: Value) {
    put(root, &format!("{base}/project.json"), &serde_json::json!({
        "name": "feature-planted",
        "arch": { "type": "ts-feature" },
        "metadata": { "layerChecks": { "sharedInputs": "unitShared" } },
        "targets": targets
    }).to_string());
    put(root, &format!("{base}/index.ts"), "");
    for ring in ["domain", "data", "state", "ui", "di", "routes"] {
        put(root, &format!("{base}/{ring}/index.ts"), "");
    }
}

#[test]
fn a_flow_test_planted_in_an_inner_ring_is_reported_with_its_path_and_the_rule_name() {
    // Given a feature with a flow test in data/ and another in ui/
    let dir = repo();
    let root = dir.path();
    let base = "frontend/app/features/planted";
    planted_feature(root, base, serde_json::json!({}));
    put(root, &format!("{base}/data/__tests__/Gateway.flow.test.tsx"), "");
    put(root, &format!("{base}/ui/__tests__/Screen.flow.test.tsx"), "");
    // When the layout check runs
    let found = report(&run(root, &[]));
    // Then only the data/ one is a flowPlacement finding, naming its path
    let placed = messages(&found, "flowPlacement");
    assert_eq!(placed.len(), 1, "{placed:?}");
    assert!(placed[0].starts_with(&format!("{base}: data/__tests__/Gateway.flow.test.tsx is a flow test in the inner ring data")), "{placed:?}");
}

#[test]
fn a_ring_target_that_reads_the_wrong_rings_or_lacks_its_ring_tag_is_a_triggers_finding() {
    // Given a feature whose di unit target skips data/, whose ui flow target reads domain/, and whose lint:ui has no ring tag; a flow test in routes/ has no target
    let dir = repo();
    let root = dir.path();
    let base = "frontend/app/features/planted";
    planted_feature(root, base, serde_json::json!({
        "test:unit:di": { "inputs": ["{projectRoot}/di/**/*", "{projectRoot}/state/**/*", "{projectRoot}/domain/**/*"], "metadata": { "tags": ["ring:di"] } },
        "test:flow:ui": { "inputs": ["{projectRoot}/ui/**/*", "{projectRoot}/domain/**/*"], "metadata": { "tags": ["ring:ui"] } },
        "lint:ui": { "inputs": ["{projectRoot}/ui/**/*"] }
    }));
    put(root, &format!("{base}/routes/__tests__/Route.flow.test.tsx"), "");
    // When the layout check runs
    let found = report(&run(root, &[]));
    // Then each wrong or missing trigger is named, and nothing else
    let mut triggers = messages(&found, "triggers");
    triggers.sort();
    assert_eq!(triggers, [
        format!("{base}: lint:ui lacks the ring:ui tag"),
        format!("{base}: ring routes holds flow tests but has no test:flow:routes target"),
        format!("{base}: test:flow:ui reads the inner ring {{projectRoot}}/domain/: an inner-ring change must not rerun flow tests"),
        format!("{base}: test:unit:di does not read {{projectRoot}}/data/, a ring di imports"),
    ]);
}
