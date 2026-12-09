//! `wf check --library-versions`: every library is registered and released one step at a time, or private-internal at 0.0.0; violations that
//! exist today sit in a list that only shrinks. Throwaway repos with one planted violation each.
use crate::support::{run_wf, RunOpts, RunResult};
use serde_json::{json, Value};
use std::path::Path;

const KNOWN: &str = "clis/pipeline/data/library-versions-known.json";

fn put(root: &Path, rel: &str, content: &str) {
    let path = root.join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, content).unwrap();
}

fn catalog(root: &Path, libraries: &[(&str, &str)]) {
    let list: Vec<Value> = libraries.iter().map(|(n, p)| json!({ "name": n, "kind": "rust", "path": p, "registry": "mla" })).collect();
    put(root, "libraries.json", &json!({ "registries": [{ "alias": "mla", "kind": "cargo-sparse", "publish": "git-sparse" }], "libraries": list }).to_string());
}

fn crate_at(root: &Path, dir: &str, name: &str, version: &str) {
    put(root, &format!("{dir}/Cargo.toml"), &format!("[package]\nname = \"{name}\"\nversion = \"{version}\"\n"));
}

fn released(root: &Path, name: &str, versions: &[&str]) {
    let lines: Vec<String> = versions.iter().map(|v| json!({ "name": name, "vers": v }).to_string()).collect();
    put(root, &format!("registry/index/{}/{}/{name}", &name[..2], &name[2..4]), &(lines.join("\n") + "\n"));
}

fn ts(root: &Path, dir: &str, package: Value) {
    put(root, &format!("{dir}/package.json"), &package.to_string());
}

fn known(root: &Path, entries: &[(&str, &str)]) {
    let list: Vec<Value> = entries.iter().map(|(k, r)| json!({ "key": k, "reason": r })).collect();
    put(root, KNOWN, &json!({ "version": 1, "known": list }).to_string());
}

fn run(root: &Path, args: &[&str]) -> RunResult {
    let mut argv = vec!["check", "--library-versions"];
    argv.extend_from_slice(args);
    run_wf(&argv, &RunOpts::default().cwd(root).clean_env())
}

/// A repository that passes: one registered, released library and one private-internal TypeScript library.
fn clean() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    catalog(root, &[("lib-alpha", "libraries/lib-alpha")]);
    crate_at(root, "libraries/lib-alpha", "lib-alpha", "0.2.1");
    released(root, "lib-alpha", &["0.1.0", "0.2.0", "0.2.1"]);
    ts(root, "frontend/libraries/logging", json!({ "name": "@lib/logging", "version": "0.0.0", "private": true }));
    ts(root, "frontend/libraries/skin", json!({ "name": "@lib/skin", "version": "0.0.0", "private": true, "dependencies": { "@lib/logging": "workspace:*" } }));
    dir
}

fn report(r: &RunResult) -> Value {
    serde_json::from_str(r.stdout.lines().next().unwrap_or("{}")).unwrap()
}

#[test]
fn a_registered_library_at_its_latest_release_and_private_internal_ts_libraries_pass() {
    // Given a registered Rust library at its latest release and two private 0.0.0 TypeScript libraries joined by workspace:*
    let dir = clean();
    // When the check runs
    let r = run(dir.path(), &[]);
    // Then it passes and counts both kinds
    assert_eq!(r.exit_code, 0, "{}", r.stderr);
    let found = report(&r);
    assert_eq!((found["libraries"]["rust"].as_u64(), found["libraries"]["ts"].as_u64(), found["new"].as_u64()), (Some(1), Some(2), Some(0)));
}

#[test]
fn a_crate_under_libraries_with_no_catalog_entry_fails_naming_it() {
    // Given a crate under libraries/ that libraries.json does not list
    let dir = clean();
    crate_at(dir.path(), "libraries/orphan", "orphan", "0.1.0");
    // When the check runs, Then it fails on that crate
    let r = run(dir.path(), &[]);
    assert_eq!(r.exit_code, 1);
    assert!(r.stderr.contains("libraries/orphan: a Rust library"), "{}", r.stderr);
}

#[test]
fn a_crate_another_workspace_takes_by_path_is_a_library_wherever_it_sits() {
    // Given a crate outside libraries/ that a crate in another workspace takes by path, with no catalog entry
    let dir = clean();
    let root = dir.path();
    put(root, "clis/Cargo.toml", "[workspace]\nmembers = [\"app\"]\n");
    put(root, "clis/app/Cargo.toml", "[package]\nname = \"app\"\nversion = \"0.1.0\"\n[dependencies]\nshared = { path = \"../../tools/shared\" }\n");
    put(root, "tools/shared/Cargo.toml", "[workspace]\n[package]\nname = \"shared\"\nversion = \"0.1.0\"\n");
    // When the check runs, Then the consumed crate fails as unregistered
    let r = run(root, &[]);
    assert_eq!(r.exit_code, 1);
    assert!(r.stderr.contains("tools/shared: a Rust library"), "{}", r.stderr);
}

#[test]
fn a_manifest_version_that_is_not_the_latest_release_fails() {
    // Given a manifest bumped past the latest release
    let dir = clean();
    crate_at(dir.path(), "libraries/lib-alpha", "lib-alpha", "0.2.2");
    // When the check runs, Then it fails naming both versions
    let r = run(dir.path(), &[]);
    assert_eq!(r.exit_code, 1);
    assert!(r.stderr.contains("lib-alpha: manifest 0.2.2 is not the latest released 0.2.1"), "{}", r.stderr);
}

#[test]
fn a_skipped_version_in_the_index_fails() {
    // Given a release history that jumps from 0.2.0 to 0.2.2
    let dir = clean();
    released(dir.path(), "lib-alpha", &["0.2.0", "0.2.2"]);
    crate_at(dir.path(), "libraries/lib-alpha", "lib-alpha", "0.2.2");
    // When the check runs, Then the skip fails
    let r = run(dir.path(), &[]);
    assert_eq!(r.exit_code, 1);
    assert!(r.stderr.contains("0.2.2 followed 0.2.0"), "{}", r.stderr);
}

#[test]
fn a_version_listed_after_a_higher_one_fails() {
    // Given an index whose last line is lower than the one before it
    let dir = clean();
    released(dir.path(), "lib-alpha", &["0.2.0", "0.2.1", "0.2.0"]);
    // When the check runs, Then the order fails
    let r = run(dir.path(), &[]);
    assert_eq!(r.exit_code, 1);
    assert!(r.stderr.contains("lists 0.2.0 after 0.2.1"), "{}", r.stderr);
}

#[test]
fn a_registered_library_with_no_release_fails() {
    // Given a catalog entry whose crate was never released
    let dir = clean();
    catalog(dir.path(), &[("lib-alpha", "libraries/lib-alpha"), ("lib-beta", "libraries/lib-beta")]);
    crate_at(dir.path(), "libraries/lib-beta", "lib-beta", "0.1.0");
    // When the check runs, Then it fails as unpublished
    let r = run(dir.path(), &[]);
    assert_eq!(r.exit_code, 1);
    assert!(r.stderr.contains("lib-beta: registered but registry/index has no release"), "{}", r.stderr);
}

#[test]
fn a_path_dependency_on_a_registered_library_fails() {
    // Given a service that names the registered library by path
    let dir = clean();
    put(dir.path(), "backend/svc/Cargo.toml", "[package]\nname = \"svc\"\n[dependencies]\nlib-alpha = { path = \"../../libraries/lib-alpha\" }\n");
    // When the check runs, Then it fails naming the manifest
    let r = run(dir.path(), &[]);
    assert_eq!(r.exit_code, 1);
    assert!(r.stderr.contains("backend/svc/Cargo.toml: path dependency on the released library lib-alpha"), "{}", r.stderr);
}

#[test]
fn typescript_libraries_break_the_policy_four_ways() {
    // Given a library with no version, a public one with no publishConfig, a private one at 1.0.0 and one that takes a sibling by version
    let dir = clean();
    let root = dir.path();
    ts(root, "frontend/libraries/a-bare", json!({ "name": "@lib/a-bare", "private": true }));
    ts(root, "frontend/libraries/b-public", json!({ "name": "@lib/b-public", "version": "0.0.0" }));
    ts(root, "frontend/libraries/c-loud", json!({ "name": "@lib/c-loud", "version": "1.0.0", "private": true }));
    ts(root, "frontend/libraries/d-linked", json!({ "name": "@lib/d-linked", "version": "0.0.0", "private": true, "dependencies": { "@lib/logging": "^0.0.1" } }));
    // When the check runs, Then each is named once
    let r = run(root, &[]);
    assert_eq!(r.exit_code, 1);
    for want in ["a-bare: no version", "b-public: not private and no publishConfig", "c-loud: a private-internal library is 0.0.0, not 1.0.0", "d-linked: @lib/logging is `^0.0.1`"] {
        assert!(r.stderr.contains(want), "{want}: {}", r.stderr);
    }
}

#[test]
fn a_published_typescript_library_with_a_publish_config_and_a_semver_passes() {
    // Given a public library that says where it publishes
    let dir = clean();
    ts(dir.path(), "frontend/libraries/open", json!({ "name": "@lib/open", "version": "1.2.0", "publishConfig": { "access": "public" } }));
    // When the check runs, Then it passes
    assert_eq!(run(dir.path(), &[]).exit_code, 0);
}

#[test]
fn a_recorded_violation_passes_and_an_entry_that_no_longer_occurs_fails() {
    // Given a private library at 1.0.0 that the known list records
    let dir = clean();
    let root = dir.path();
    ts(root, "frontend/libraries/c-loud", json!({ "name": "@lib/c-loud", "version": "1.0.0", "private": true }));
    known(root, &[("ts-version|frontend/libraries/c-loud", "legacy version")]);
    // When the check runs, Then it passes and counts it as known
    let r = run(root, &[]);
    assert_eq!(r.exit_code, 0, "{}", r.stderr);
    assert_eq!(report(&r)["known"], 1);
    // And when the library is fixed but the entry stays, Then the stale entry fails
    ts(root, "frontend/libraries/c-loud", json!({ "name": "@lib/c-loud", "version": "0.0.0", "private": true }));
    let r = run(root, &[]);
    assert_eq!(r.exit_code, 1);
    assert!(r.stderr.contains("`ts-version|frontend/libraries/c-loud` no longer occurs"), "{}", r.stderr);
}

#[test]
fn a_known_entry_without_a_reason_fails() {
    // Given a recorded violation whose reason is empty
    let dir = clean();
    let root = dir.path();
    ts(root, "frontend/libraries/c-loud", json!({ "name": "@lib/c-loud", "version": "1.0.0", "private": true }));
    known(root, &[("ts-version|frontend/libraries/c-loud", "")]);
    // When the check runs, Then it fails
    let r = run(root, &[]);
    assert_eq!(r.exit_code, 1);
    assert!(r.stderr.contains("has no reason"), "{}", r.stderr);
}

#[test]
fn write_known_records_the_current_findings_and_keeps_their_reasons() {
    // Given a violation and a known list that has a reason for it
    let dir = clean();
    let root = dir.path();
    ts(root, "frontend/libraries/c-loud", json!({ "name": "@lib/c-loud", "version": "1.0.0", "private": true }));
    crate_at(root, "libraries/orphan", "orphan", "0.1.0");
    known(root, &[("ts-version|frontend/libraries/c-loud", "kept reason")]);
    // When the list is rewritten
    let r = run(root, &["--write-known"]);
    // Then both findings are recorded, the old reason is kept and the check passes
    assert_eq!(r.exit_code, 0, "{}", r.stderr);
    let written: Value = serde_json::from_str(&std::fs::read_to_string(root.join(KNOWN)).unwrap()).unwrap();
    let list = written["known"].as_array().unwrap();
    assert_eq!(list.len(), 2);
    assert!(list.iter().any(|e| e["key"] == "ts-version|frontend/libraries/c-loud" && e["reason"] == "kept reason"));
}
