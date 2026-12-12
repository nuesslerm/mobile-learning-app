use super::support::*;

fn released_twice() -> Repo {
    let repo = Repo::new(&libraries_json("mla", "", ""));
    for _ in 0..2 {
        assert_eq!(repo.lib(&["release", "fixture-core", "patch"]).exit_code, 0);
        repo.settle();
    }
    repo
}

#[test]
fn outdated_names_the_consumers_pinned_or_required_below_the_latest_release_and_says_third_party_is_not_checked() {
    // Given 0.1.1 and 0.1.2 released, a service locked at 0.1.1 requiring `=0.1.1`, and one locked at the latest
    let repo = released_twice();
    repo.write("services/a/Cargo.lock", &lock("fixture-core", "0.1.1", true));
    repo.write("services/a/Cargo.toml", "[package]\nname = \"a\"\nversion = \"0.1.0\"\n[dependencies]\nfixture-core = { version = \"=0.1.1\", registry = \"mla\" }\n");
    repo.write("services/b/Cargo.lock", &lock("fixture-core", "0.1.2", true));
    repo.commit("consumers");

    // When outdated runs
    let r = repo.lib(&["outdated", "--json"]);

    // Then one JSON object names the manifest, the latest, the lagging pin and requirement, and the skipped third-party check
    assert_eq!(r.exit_code, 0, "{}{}", r.stdout, r.stderr);
    assert_eq!(r.stdout.trim().lines().count(), 1);
    let out = last_json(&r);
    let core = &out["libraries"][0];
    assert_eq!((core["name"].as_str(), core["manifest"].as_str(), core["latest"].as_str(), core["manifestMatchesLatest"].clone()), (Some("fixture-core"), Some("0.1.2"), Some("0.1.2"), serde_json::json!(true)));
    assert_eq!(core["pinnedBelowLatest"], serde_json::json!([{ "service": "services/a", "pinned": "0.1.1", "behind": 1 }]));
    assert_eq!(core["requirements"], serde_json::json!([{ "manifest": "services/a/Cargo.toml", "req": "=0.1.1", "matchesLatest": false }]));
    assert_eq!(out["summary"], serde_json::json!({ "libraries": 1, "withLaggingConsumers": 1, "manifestMismatches": 0 }));
    assert_eq!(out["thirdParty"]["checked"], false);
}

#[test]
fn outdated_reports_a_manifest_that_is_not_the_latest_release() {
    // Given two releases and a manifest edited past the latest one
    let repo = released_twice();
    repo.core("0.1.3", "pub fn answer() -> u32 { 42 }\n");
    repo.commit("edit");

    // When outdated runs
    let r = repo.lib(&["outdated"]);

    // Then the library is a manifest mismatch and nothing lags
    assert_eq!(r.exit_code, 0, "{}{}", r.stdout, r.stderr);
    let out = last_json(&r);
    assert_eq!((out["libraries"][0]["manifestMatchesLatest"].clone(), out["summary"]["manifestMismatches"].clone(), out["summary"]["withLaggingConsumers"].clone()), (serde_json::json!(false), serde_json::json!(1), serde_json::json!(0)));
}
