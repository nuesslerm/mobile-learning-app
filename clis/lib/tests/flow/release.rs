use super::support::*;

fn consumer(repo: &Repo, deps: &str) -> std::path::PathBuf {
    let dir = repo.dir.path().join("consumer");
    write(&dir.join("Cargo.toml"), &crate_manifest("consumer", "0.1.0", deps));
    write(&dir.join("src/main.rs"), "fn main() { println!(\"{}\", fixture_core::answer()); }\n");
    dir.join("Cargo.toml")
}

const CRATE: &str = "crates/fixture-core/0.1.1.crate";
const INDEX: &str = "index/fi/xt/fixture-core";

fn origin_has(repo: &Repo, path: &str) -> bool {
    std::process::Command::new("git").arg("-C").arg(repo.dir.path().join("origin.git")).args(["cat-file", "-e", &format!("dev:{path}")]).status().unwrap().success()
}

#[test]
fn a_released_crate_and_its_index_are_committed_to_dev_under_registry_and_need_no_link() {
    // Given a library at 0.1.0 and an empty registry
    let repo = Repo::new(&libraries_json("mla", "", ""));

    // When it is released as a patch
    let r = repo.lib(&["release", "fixture-core", "patch"]);

    // Then the crate, its index file and config.json are written under registry/ and pushed to origin in one commit with the raised version
    assert_eq!(r.exit_code, 0, "{}{}", r.stdout, r.stderr);
    let out = last_json(&r);
    assert_eq!((out["ok"].clone(), out["version"].as_str(), out["previous"].as_str(), out["publisher"].as_str()), (true.into(), Some("0.1.1"), Some("0.1.0"), Some("git-sparse")));
    assert_eq!(out["objects"], serde_json::json!(["crates/fixture-core/0.1.1.crate", "index/fi/xt/fixture-core", "index/config.json"]));
    assert!(repo.read("libs/fixture-core/Cargo.toml").contains("version = \"0.1.1\""));
    assert_eq!(repo.registry.names(), [CRATE, "index/config.json", INDEX]);
    for name in [CRATE, "index/config.json", INDEX] {
        assert!(origin_has(&repo, &format!("registry/{name}")), "{name}");
    }
    let pushed = git(&repo.work(), &["show", "--name-only", "--format=", "origin/dev"]);
    assert!(pushed.contains("libs/fixture-core/Cargo.toml") && pushed.contains(CRATE), "{pushed}");
    assert_eq!(git(&repo.work(), &["status", "--porcelain", "--", "libs"]), "");
    let line: serde_json::Value = serde_json::from_str(repo.registry.text(INDEX).unwrap().lines().next().unwrap()).unwrap();
    assert_eq!((line["name"].as_str(), line["vers"].as_str(), line["yanked"].as_bool()), (Some("fixture-core"), Some("0.1.1"), Some(false)));
    assert_eq!(line["cksum"].as_str(), Some(sha256_hex(&repo.registry.get(CRATE).unwrap()).as_str()));
}

#[test]
fn config_json_sends_downloads_to_the_public_crates_path_and_is_the_same_bytes_the_public_reads_serve() {
    // Given a release
    let repo = Repo::new(&libraries_json("mla", "", ""));
    assert_eq!(repo.lib(&["release", "fixture-core", "patch"]).exit_code, 0);

    // When config.json is read from the checkout and from the public reads
    let stored = repo.registry.text("index/config.json").unwrap();
    let (status, served) = repo.proxy.fetch("/index/config.json");

    // Then it is exactly {"dl": <public base>/crates/{crate}/{version}.crate} with no api field, and both agree byte for byte
    assert_eq!(stored, format!("{{\"dl\":\"{}/crates/{{crate}}/{{version}}.crate\"}}\n", repo.proxy.base()));
    assert_eq!((status, served), (200, stored.into_bytes()));
}

#[test]
fn a_consumers_cargo_resolves_through_the_public_reads_downloads_the_crate_from_its_dl_route_and_locks_no_link() {
    // Given a released library and a consumer that resolves it from the registry
    let repo = Repo::new(&libraries_json("mla", "", ""));
    assert_eq!(repo.lib(&["release", "fixture-core", "patch"]).exit_code, 0);
    let manifest = consumer(&repo, "fixture-core = { version = \"0.1.1\", registry = \"mla\" }\n");

    // When cargo resolves and builds it
    assert_eq!(repo.cargo_run(&manifest, &[("CARGO_REGISTRIES_MLA_INDEX", &repo.proxy_index())]), "42");

    // Then the consumer's Cargo.lock names the public index as the source
    let lock = std::fs::read_to_string(manifest.with_file_name("Cargo.lock")).unwrap();
    assert!(lock.contains(&format!("source = \"{}\"", repo.proxy_index())), "{lock}");
    // And the crate bytes came from the public /crates route, the index through /index
    let asked = repo.proxy.requests();
    assert!(asked.contains(&"/crates/fixture-core/0.1.1.crate".to_string()) && asked.contains(&"/index/config.json".to_string()) && asked.contains(&"/index/fi/xt/fixture-core".to_string()), "{asked:?}");
}

#[test]
fn two_releases_in_a_row_leave_one_index_file_listing_both_versions() {
    // Given a library released once and settled
    let repo = Repo::new(&libraries_json("mla", "", ""));
    let first = repo.lib(&["release", "fixture-core", "patch"]);
    repo.settle();

    // When it is released again
    let second = repo.lib(&["release", "fixture-core", "patch"]);

    // Then both succeed and the index file lists both versions
    assert_eq!((first.exit_code, second.exit_code), (0, 0), "{}{}{}{}", first.stdout, first.stderr, second.stdout, second.stderr);
    assert_eq!(repo.registry.text(INDEX).unwrap().lines().count(), 2);
}

#[test]
fn a_version_already_in_the_index_is_refused_even_when_its_crate_is_missing() {
    // Given an index that already lists 0.1.1 (its crate not stored), committed and pushed
    let repo = Repo::new(&libraries_json("mla", "", ""));
    repo.registry.put(INDEX, b"{\"name\":\"fixture-core\",\"vers\":\"0.1.1\",\"deps\":[],\"cksum\":\"x\",\"features\":{},\"yanked\":false}\n");
    repo.settle();

    // When 0.1.1 is released
    let r = repo.lib(&["release", "fixture-core", "patch"]);

    // Then it is refused as already released and no crate is stored
    assert_eq!(r.exit_code, 1);
    assert!(last_json(&r)["error"].as_str().unwrap().contains("already released"), "{}", r.stdout);
    assert_eq!(repo.registry.names(), [INDEX]);
}

#[test]
fn a_version_already_in_the_registry_is_refused_and_nothing_is_changed() {
    // Given 0.1.1 released, and a checkout still at 0.1.0 (another branch released first)
    let repo = Repo::new(&libraries_json("mla", "", ""));
    assert_eq!(repo.lib(&["release", "fixture-core", "patch"]).exit_code, 0);
    let before = repo.registry.get(CRATE).unwrap();
    repo.core("0.1.0", "pub fn answer() -> u32 { 7 }\n");
    repo.settle();

    // When the same version is released again
    let r = repo.lib(&["release", "fixture-core", "patch"]);

    // Then it is refused with a next step, the manifest is untouched and the stored crate is the first one
    assert_eq!(r.exit_code, 1);
    let out = last_json(&r);
    assert!(out["ok"] == false && out["error"].as_str().unwrap().contains("already released") && out["next"].is_string(), "{out}");
    assert!(repo.read("libs/fixture-core/Cargo.toml").contains("version = \"0.1.0\""));
    assert_eq!(repo.registry.get(CRATE).unwrap(), before);
}

#[test]
fn a_crate_that_does_not_package_leaves_the_manifest_and_the_registry_as_they_were() {
    // Given a library whose source does not compile
    let repo = Repo::new(&libraries_json("mla", "", ""));
    repo.core("0.1.0", "pub fn answer() -> u32 { not rust }\n");
    repo.settle();

    // When it is released
    let r = repo.lib(&["release", "fixture-core", "minor"]);

    // Then it fails with cargo's reason, the version is restored and nothing was stored
    assert_eq!(r.exit_code, 1);
    let out = last_json(&r);
    assert!(out["ok"] == false && out["error"].as_str().unwrap().contains("cargo package failed") && out["next"].is_string(), "{out}");
    assert!(repo.read("libs/fixture-core/Cargo.toml").contains("version = \"0.1.0\""));
    assert!(repo.registry.names().is_empty());
}

#[test]
fn a_library_that_depends_on_another_released_library_resolves_both_through_its_index_entry() {
    // Given fixture-core released and fixture-app depending on it from the registry
    let libs = r#",
    { "name": "fixture-app", "kind": "rust", "path": "libs/fixture-app", "registry": "mla" }"#;
    let repo = Repo::new(&libraries_json("mla", "", libs));
    assert_eq!(repo.lib(&["release", "fixture-core", "patch"]).exit_code, 0);
    repo.write("libs/fixture-app/Cargo.toml", &crate_manifest("fixture-app", "0.1.0", "fixture-core = { version = \"0.1.1\", registry = \"mla\", path = \"../fixture-core\" }\n"));
    repo.write("libs/fixture-app/src/lib.rs", "pub fn answer() -> u32 { fixture_core::answer() }\n");
    repo.settle();

    // When fixture-app is released
    let r = repo.lib(&["release", "fixture-app", "patch"]);

    // Then its index line names the dependency on this registry
    assert_eq!(r.exit_code, 0, "{}{}", r.stdout, r.stderr);
    let line: serde_json::Value = serde_json::from_str(repo.registry.text("index/fi/xt/fixture-app").unwrap().lines().next().unwrap()).unwrap();
    assert_eq!((line["deps"][0]["name"].as_str(), line["deps"][0]["req"].as_str(), line["deps"][0]["registry"].is_null()), (Some("fixture-core"), Some("^0.1.1"), true));

    // And a consumer of fixture-app alone builds, with cargo fetching fixture-core by that entry
    let dir = repo.dir.path().join("consumer");
    write(&dir.join("Cargo.toml"), &crate_manifest("consumer", "0.1.0", "fixture-app = { version = \"0.1.1\", registry = \"mla\" }\n"));
    write(&dir.join("src/main.rs"), "fn main() { println!(\"{}\", fixture_app::answer()); }\n");
    assert_eq!(repo.cargo_run(&dir.join("Cargo.toml"), &[("CARGO_REGISTRIES_MLA_INDEX", &repo.proxy_index())]), "42");
}

#[test]
fn a_registry_with_the_cargo_publish_api_receives_the_crate_with_its_own_token_and_the_consumer_builds_from_it() {
    // Given a library whose registry is another sparse registry with a publish API, and a token in the environment
    let fake = CargoRegistryFake::start();
    let extra = format!(r#",
    {{ "alias": "hosted", "kind": "cargo-sparse", "url": "{}", "tokenEnv": "HOSTED_TOKEN", "publish": "cargo-publish" }}"#, fake.index_url());
    let mut repo = Repo::new(&libraries_json("hosted", &extra, ""));
    repo.env.push(("HOSTED_TOKEN".into(), "hosted-secret-value".into()));

    // When it is released
    let r = repo.lib(&["release", "fixture-core", "patch"]);

    // Then that registry was sent fixture-core 0.1.1 with the token, nothing was written to registry/ and the token is not printed
    assert_eq!(r.exit_code, 0, "{}{}", r.stdout, r.stderr);
    assert_eq!(fake.received().iter().map(|x| (x.name.as_str(), x.vers.as_str(), x.token.as_deref())).collect::<Vec<_>>(), [("fixture-core", "0.1.1", Some("hosted-secret-value"))]);
    assert_eq!(last_json(&r)["publisher"], "cargo-publish");
    assert!(repo.registry.names().is_empty());
    assert!(!r.stdout.contains("hosted-secret-value") && !r.stderr.contains("hosted-secret-value"));

    // And a consumer naming that alias builds from it: the same release, a different registry kind
    let manifest = consumer(&repo, "fixture-core = { version = \"0.1.1\", registry = \"hosted\" }\n");
    assert_eq!(repo.cargo_run(&manifest, &[("CARGO_REGISTRIES_HOSTED_INDEX", &fake.index_url())]), "42");
}

#[test]
fn a_registry_without_a_publish_adapter_or_without_its_token_is_refused_with_a_next_step() {
    // Given a read-only registry and a cargo-publish registry whose token variable is unset
    let extra = r#",
    { "alias": "ro", "kind": "cargo-sparse", "url": "sparse+http://127.0.0.1:1/", "tokenEnv": null, "publish": null },
    { "alias": "tokenless", "kind": "cargo-sparse", "url": "sparse+http://127.0.0.1:1/", "tokenEnv": "NO_SUCH_TOKEN_VARIABLE", "publish": "cargo-publish" }"#;
    for (alias, said) in [("ro", "read-only"), ("tokenless", "NO_SUCH_TOKEN_VARIABLE")] {
        let repo = Repo::new(&libraries_json(alias, extra, ""));

        // When the library is released
        let r = repo.lib(&["release", "fixture-core", "patch"]);

        // Then the refusal names the reason and the manifest is untouched
        assert_eq!(r.exit_code, 1, "{alias}");
        assert!(last_json(&r)["error"].as_str().unwrap().contains(said), "{alias}: {}", r.stdout);
        assert!(repo.read("libs/fixture-core/Cargo.toml").contains("version = \"0.1.0\""));
    }
}

#[test]
fn a_release_publishes_only_committed_pushed_files_free_of_credentials_and_otherwise_stops_before_storing() {
    // Given a library, pushed
    let repo = Repo::new(&libraries_json("mla", "", ""));
    let refused = |what: &str, wants: &str| {
        // When it is released, Then it is refused naming why, the manifest is as it was and nothing was stored
        let r = repo.lib(&["release", "fixture-core", "patch"]);
        assert_eq!(r.exit_code, 1, "{what}: {}{}", r.stdout, r.stderr);
        assert!(last_json(&r)["error"].as_str().unwrap().contains(wants), "{what}: {}", r.stdout);
        assert!(repo.read("libs/fixture-core/Cargo.toml").contains("version = \"0.1.0\""), "{what}");
        assert!(repo.registry.names().is_empty(), "{what}");
    };

    // Given a source file edited and not committed
    repo.core("0.1.0", "pub fn answer() -> u32 { 7 }\n");
    refused("uncommitted edit", "differs from HEAD");

    // Given it committed but not pushed
    repo.commit("edit");
    refused("unpushed commit", "HEAD is not on origin/dev");
    repo.push();

    // Given a file the package would carry that git does not track
    std::fs::create_dir_all(repo.work().join("libs/fixture-core/src")).unwrap();
    repo.write("libs/fixture-core/src/extra.rs", "pub const X: u32 = 1;\n");
    refused("untracked file", "is not tracked by git");
    repo.settle();

    // Given a credential-shaped string in a committed, pushed file
    repo.write("libs/fixture-core/src/extra.rs", "pub const T: &str = \"ghp_0123456789abcdefghijklmnopqrstuvwxyz\";\n");
    repo.settle();
    refused("a credential", "a GitHub token");

    // Given a wider shape: a secret-named value assigned a literal
    repo.write("libs/fixture-core/src/extra.rs", "pub const API_TOKEN: &str = \"abc123def456ghi789jkl\";\n");
    repo.settle();
    refused("a named literal", "a secret-named value assigned a literal");
}

#[test]
fn a_release_refuses_a_file_that_holds_a_value_the_vault_holds_and_a_manifest_that_names_nothing_to_ship() {
    // Given a library whose source holds a value the environment backend holds as a registered secret
    let mut repo = Repo::new(&libraries_json("mla", "", ""));
    repo.env.push(("GROQ_API_KEY".into(), "correct-horse-battery-staple".into()));
    repo.write("libs/fixture-core/src/extra.rs", "pub const HOST: &str = \"correct-horse-battery-staple\";\n");
    repo.settle();

    // When it is released
    let r = repo.lib(&["release", "fixture-core", "patch"]);

    // Then it is refused with the way out, nothing is stored and the manifest is as it was
    assert_eq!(r.exit_code, 1, "{}{}", r.stdout, r.stderr);
    let error = last_json(&r)["error"].as_str().unwrap().to_string();
    assert!(error.contains("a value the vault holds") && !error.contains("correct-horse-battery-staple"), "{error}");
    assert!(last_json(&r)["next"].as_str().unwrap().contains("at runtime"), "{}", r.stdout);
    assert!(repo.registry.names().is_empty());

    // Given the value gone and the manifest without an include list
    repo.write("libs/fixture-core/src/extra.rs", "pub const HOST: &str = \"example.org\";\n");
    let manifest = repo.read("libs/fixture-core/Cargo.toml").replace("include = [\"src/**\", \"Cargo.toml\"]\n", "");
    repo.write("libs/fixture-core/Cargo.toml", &manifest);
    repo.settle();

    // When it is released, Then the manifest is asked to name what ships
    let r = repo.lib(&["release", "fixture-core", "patch"]);
    assert_eq!(r.exit_code, 1, "{}{}", r.stdout, r.stderr);
    assert!(last_json(&r)["error"].as_str().unwrap().contains("no `include` list"), "{}", r.stdout);
    assert!(repo.registry.names().is_empty());
}

#[test]
fn a_release_to_a_git_registry_is_refused_while_origin_holds_registry_entries_this_checkout_lacks() {
    // Given origin/dev with a registry file this checkout has not pulled
    let repo = Repo::new(&libraries_json("mla", "", ""));
    let other = repo.dir.path().join("other");
    let origin = repo.dir.path().join("origin.git");
    let run = |dir: &std::path::Path, args: &[&str]| assert!(std::process::Command::new("git").arg("-C").arg(dir).args(args).status().unwrap().success(), "{args:?}");
    run(repo.dir.path(), &["clone", "-q", "-b", "dev", origin.to_str().unwrap(), "other"]);
    write(&other.join("registry/index/zz/zz/zzzz"), "{}\n");
    run(&other, &["add", "-A"]);
    run(&other, &["-c", "user.email=t@example.com", "-c", "user.name=t", "commit", "-q", "-m", "registry entry"]);
    run(&other, &["push", "-q", "origin", "dev"]);

    // When the library is released
    let r = repo.lib(&["release", "fixture-core", "patch"]);

    // Then it is refused with the way out and the manifest is as it was
    assert_eq!(r.exit_code, 1, "{}{}", r.stdout, r.stderr);
    assert!(last_json(&r)["next"].as_str().unwrap().contains("pull --rebase"), "{}", r.stdout);
    assert!(repo.read("libs/fixture-core/Cargo.toml").contains("version = \"0.1.0\""));
}

#[test]
fn a_release_to_a_git_registry_commits_with_a_hook_that_uses_git_and_refuses_while_something_else_is_staged() {
    // Given a pre-commit hook that runs git in a repository of its own, as the gate's tests do, and a file staged outside registry/
    let repo = Repo::new(&libraries_json("mla", "", ""));
    let hook = repo.work().join(".git/hooks/pre-commit");
    write(&hook, "#!/bin/sh\nd=$(mktemp -d) && git -C \"$d\" init -q && echo x > \"$d/f\" && git -C \"$d\" add -A\n");
    std::process::Command::new("chmod").arg("+x").arg(&hook).status().unwrap();
    repo.write("notes.txt", "staged\n");
    git(&repo.work(), &["add", "notes.txt"]);

    // When the library is released, Then it is refused naming the staged file and the manifest is as it was
    let refused = repo.lib(&["release", "fixture-core", "patch"]);
    assert_eq!(refused.exit_code, 1, "{}", refused.stdout);
    assert!(last_json(&refused)["error"].as_str().unwrap().contains("notes.txt is staged"), "{}", refused.stdout);
    assert!(repo.read("libs/fixture-core/Cargo.toml").contains("version = \"0.1.0\""));

    // Given it unstaged, When it is released, Then the hook ran and the commit reached origin
    git(&repo.work(), &["reset", "-q", "notes.txt"]);
    let r = repo.lib(&["release", "fixture-core", "patch"]);
    assert_eq!(r.exit_code, 0, "{}{}", r.stdout, r.stderr);
    assert!(origin_has(&repo, "registry/index/config.json"));
}
