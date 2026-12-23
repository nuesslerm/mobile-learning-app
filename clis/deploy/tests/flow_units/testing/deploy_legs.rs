use crate::support::deploy_legs::{append, apps, rechecksum, Repo};
use crate::support::{repo_root, run_wf, RunOpts};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

#[test]
fn given_no_changes_when_the_push_is_planned_then_no_leg_or_update_ships() {
    let repo = Repo::copy();
    let plan = repo.plan_after(|_| {});
    assert_eq!(plan["legs"], json!([]));
    assert_eq!(plan["easUpdate"], json!({ "publish": false, "why": [] }));
}

#[test]
fn an_edit_of_the_backend_kit_workspace_manifest_or_lockfile_ships_no_service() {
    let repo = Repo::copy();
    // Given every service has a Cargo workspace of its own, When the manifest or the lockfile of backend/ (the service-kit's own workspace) changes
    let manifest = repo.legs_after(|dir| append(dir, "backend/Cargo.toml"));
    let lock = repo.legs_after(|dir| rechecksum(dir, "backend/Cargo.lock", "tokio"));
    // Then no service image is rebuilt: none of them copies it
    assert_eq!((apps(&manifest), apps(&lock)), (Vec::<&str>::new(), Vec::<&str>::new()));
}

#[test]
fn an_edit_under_the_git_contract_rebuilds_no_service_until_it_is_released() {
    let root = repo_root();
    let registry: Vec<Value> = serde_json::from_str(&std::fs::read_to_string(root.join("infra/oracle-cloud/vm-apps.json")).unwrap()).unwrap();
    // Given the git contract is a library released to the registry, so no service's Dockerfile copies its directory
    let dockerfiles: Vec<PathBuf> = registry
        .iter()
        .map(|a| root.join(a["repoPath"].as_str().unwrap()).join("Dockerfile"))
        .chain(["infra/mla-map/Dockerfile", "infra/rca-exec/Dockerfile"].map(|d| root.join(d)))
        .collect();
    let copying: Vec<&PathBuf> = dockerfiles.iter().filter(|p| std::fs::read_to_string(p).is_ok_and(|d| d.lines().any(|l| l.starts_with("COPY libraries/agent-api/agent-api-git ")))).collect();
    assert_eq!(copying, Vec::<&PathBuf>::new());

    // When its code changes without a release, Then no service ships
    let repo = Repo::copy();
    let legs = repo.legs_after(|dir| append(dir, "libraries/agent-api/agent-api-git/src/lib.rs"));
    assert_eq!(apps(&legs), Vec::<&str>::new());
}

#[test]
fn a_named_service_deploys_whatever_changed_and_an_unknown_name_deploys_nothing() {
    // Given a base and a commit that touches no service's images
    let repo = Repo::copy();

    // When the plan is asked with --also naming reporting-service, remote-chat-agent and a name that is no service
    let plan = repo.plan_with(&["--also", "reporting-service,remote-chat-agent,no-such-service"], |_| {});

    // Then exactly the two real services are planned, remote-chat-agent first, each because it was forced
    let legs: Vec<(String, Vec<String>)> = plan["legs"].as_array().unwrap().iter().map(|l| (l["app"].as_str().unwrap().to_string(), l["why"].as_array().unwrap().iter().map(|w| w.as_str().unwrap().to_string()).collect())).collect();
    assert_eq!(legs, [("remote-chat-agent".to_string(), vec!["forced".to_string()]), ("reporting-service".to_string(), vec!["forced".to_string()])]);

    // and without --also the same commit plans no leg
    assert!(repo.plan_after(|_| {})["legs"].as_array().unwrap().is_empty());
}


#[test]
fn given_an_image_map_when_forced_then_the_plan_keeps_disabled_images_out() {
    // Given the default image map and a complete override that changes both deploy legs
    let root = repo_root();
    let map = root.join(".github/image-maps/default.json");
    let mut config: Value = serde_json::from_str(&std::fs::read_to_string(&map).unwrap()).unwrap();
    config["t3-serve"] = json!(false);
    config["orca-serve"] = json!(false);
    config["reporting-service"] = json!({ "app": "reporting-service" });
    let override_file = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(override_file.path(), config.to_string()).unwrap();

    // When both maps go through the planner even with --force
    let planned_apps = |path: &Path| {
        let args = ["ci", "plan", "legs", "--force", "--image-map", path.to_str().unwrap()];
        let result = run_wf(&args, &RunOpts::default().cwd(&root));
        assert_eq!(result.exit_code, 0, "{}\n{}", result.stdout, result.stderr);
        serde_json::from_str::<Value>(&result.stdout).unwrap()["legs"].as_array().unwrap().iter()
            .map(|leg| leg["app"].as_str().unwrap().to_string()).collect::<Vec<_>>()
    };

    // Then only the explicitly enabled images' apps are planned for building and deployment
    assert_eq!(planned_apps(&map), ["t3-serve", "orca-serve"]);
    assert_eq!(planned_apps(override_file.path()), ["reporting-service"]);

    // Given an invalid deploy config, the same planner refuses to produce a matrix
    config["logger-cli"] = json!(true);
    std::fs::write(override_file.path(), config.to_string()).unwrap();
    let args = ["ci", "plan", "legs", "--force", "--image-map", override_file.path().to_str().unwrap()];
    let result = run_wf(&args, &RunOpts::default().cwd(&root));
    assert_ne!(result.exit_code, 0);
    assert!(result.stderr.contains("image logger-cli needs false or an object"), "{}", result.stderr);
}
