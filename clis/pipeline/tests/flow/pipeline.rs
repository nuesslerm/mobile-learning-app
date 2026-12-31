//! What the repository's own `e2e` scripts, workflows and `mise.toml` say, read as they are.
use crate::support::workspace::Workspace;
use crate::support::{create_stub, SlotSandbox};
use serde_json::{json, Value};
use std::path::PathBuf;

#[test]
fn the_repos_android_tests_run_against_the_update_and_the_browser_ones_against_the_export() {
    // Given the repository's own e2e tests
    let s = SlotSandbox::new("wf-flow-headers-");
    s.stub("pnpm", "printf '[]'");
    let e2e = crate::support::repo_root().join("e2e").display().to_string();
    let r = s.run(&["ci", "plan", "tests", "--all", "--json"], &[("WF_TEST_E2E_DIR", e2e.as_str()), ("WF_TEST_REPO", s.repo.display().to_string().as_str())]);
    // When they are planned
    let v: Value = serde_json::from_str(r.stdout.trim()).unwrap_or_else(|_| panic!("{}{}", r.stdout, r.stderr));
    let rows: Vec<(&str, &str, &str, bool)> = v["tests"].as_array().unwrap().iter().map(|t| (t["name"].as_str().unwrap(), t["platform"].as_str().unwrap(), t["against"].as_str().unwrap(), t["focus"] == true)).collect();
    // Then every focused Android test loads the update CI publishes, every browser test the export, and no test, focused or not,
    // is against the dev Metro (the debugger probe is a browser test now)
    let names = |platform: &str, against: &str, focus: bool| rows.iter().filter(|r| r.1 == platform && r.2 == against && r.3 == focus).map(|r| r.0).collect::<Vec<_>>();
    for platform in ["android", "ios"] {
        assert_eq!(names(platform, "update", true), ["leetcode-native", "rca-native", "tamil-native"], "{rows:?}");
    }
    assert_eq!(names("android", "update", false), ["agent-dock-android", "console-sheet-android", "editor-highlight", "stop-probe"], "{rows:?}");
    assert!(rows.iter().all(|r| r.2 != "metro"), "a test is still against the dev Metro: {rows:?}");
    assert!(rows.contains(&("debugger-probe", "browser", "export", false)) && !rows.iter().any(|r| r.0 == "debugger-probe" && r.1 == "android"), "{rows:?}");
    assert!(!rows.iter().any(|r| r.0 == "metro-smoke"), "the Metro smoke is retired: {rows:?}");
    assert!(rows.iter().filter(|r| r.1 == "browser").all(|r| r.2 == "export"), "{rows:?}");
    assert!(!rows.iter().any(|r| r.0 == "update-vs-metro"), "the benchmark is retired: {rows:?}");
}

#[test]
fn no_e2e_script_names_the_dev_metro_or_a_host_that_served_it() {
    // Given the repository's own e2e scripts
    let dir = crate::support::repo_root().join("e2e");
    // When every line of them is read for the Metro's host, its port and the tailnet address it once had
    let mut named = Vec::new();
    for entry in std::fs::read_dir(&dir).unwrap().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "lua")) {
        for (n, line) in std::fs::read_to_string(entry.path()).unwrap().lines().enumerate() {
            if ["metro-runner", ":20000", "100.112."].iter().any(|needle| line.contains(needle)) {
                named.push(format!("{}:{}: {line}", entry.file_name().to_string_lossy(), n + 1));
            }
        }
    }
    // Then none does: a script that needs a link is handed one
    assert!(named.is_empty(), "{named:#?}");
}

#[test]
fn no_workflow_or_action_sets_the_nx_cache_environment_wf_gives_nx() {
    // Given every workflow and composite action of the repository
    let github = crate::support::repo_root().join(".github");
    let mut files: Vec<PathBuf> = std::fs::read_dir(github.join("workflows")).unwrap().flatten().map(|e| e.path()).collect();
    files.extend(std::fs::read_dir(github.join("actions")).unwrap().flatten().map(|e| e.path().join("action.yml")));
    // When each is read for the variables that point the build engine at a cache, skip its cache, or name the bucket's links
    let named: Vec<String> = files
        .iter()
        .filter_map(|f| std::fs::read_to_string(f).ok().map(|text| (f, text)))
        .flat_map(|(f, text)| {
            let name = f.strip_prefix(&github).unwrap().display().to_string();
            ["NX_SELF_HOSTED_REMOTE_CACHE", "NX_SKIP_NX_CACHE", "NX_CACHE_DIRECTORY", "BUILD_CACHE_READ_PAR_URL", "BUILD_CACHE_WRITE_PAR_URL"].into_iter().filter(move |v| text.contains(v)).map(move |v| format!("{name}: {v}"))
        })
        .collect();
    // Then none does: wf starts the shim, resolves the links from the vault and says whether a run may write
    assert!(named.is_empty(), "{named:#?}");
}

#[test]
fn cache_authentication_follows_the_enabled_store_profile() {
    // Given the composite cache action and a vault double
    let root = crate::support::repo_root();
    let path = root.join(".github/actions/configure-cache/action.yml");
    let action = yaml_rust2::YamlLoader::load_from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let steps = action[0]["runs"]["steps"].as_vec().unwrap();
    let decision = steps.iter().find(|step| step["id"].as_str() == Some("provider")).unwrap()["run"].as_str().unwrap();
    let login = steps.iter().find(|step| step["id"].as_str() == Some("login")).unwrap();
    assert!(login["if"].as_str().unwrap().contains("steps.provider.outputs.azure == 'true'"));
    let temp = tempfile::tempdir().unwrap();
    create_stub(&temp.path().join("bws"), "printf '%s' \"$VAULT_FIXTURE\"\n");
    let output = temp.path().join("output");
    let path = format!("{}:{}", temp.path().display(), std::env::var("PATH").unwrap());

    // When the job resolves the profile, Then only an enabled Azure backend requires sign-in
    let resolve = |profile: Value| {
        std::fs::write(&output, "").unwrap();
        let result = waits::output(std::process::Command::new("bash").args(["-eo", "pipefail", "-c", decision])
            .env("PATH", &path).env("GITHUB_OUTPUT", &output)
            .env("GITHUB_WORKSPACE", &root)
            .env("VAULT_FIXTURE", profile.to_string()).env("BWS_CI_DEPLOY_ACCESS_TOKEN", "fixture-token")
            .env_remove("BUILD_CACHE_READ_STORES"), std::time::Duration::from_secs(30)).unwrap();
        assert!(result.stdout.is_empty(), "the action must keep profile values out of the log");
        (result.status.success(), std::fs::read_to_string(&output).unwrap())
    };
    let profile = |value| json!([{"key": "BUILD_CACHE_READ_STORES", "value": value}]);
    assert_eq!(resolve(profile("s3://cache/r2, -azure://account/container")), (true, "azure=false\n".into()));
    assert_eq!(resolve(profile("s3://cache/r2, azure://account/container")), (true, "azure=true\n".into()));
    assert_eq!(resolve(profile("azure://account/container")), (true, "azure=true\n".into()));
    assert_eq!(resolve(json!([])), (false, String::new()));
    assert_eq!(resolve(profile("-azure://account/container")), (false, String::new()));
}

#[test]
fn given_the_hosted_workflows_when_their_artifacts_are_read_then_only_browser_and_android_jobs_call_e2e_and_use_what_this_run_built() {
    let root = crate::support::repo_root().join(".github");
    let read = |path: &str| std::fs::read_to_string(root.join(path)).unwrap();
    // Given the workflows that run targets
    for path in ["ci-compiled-graph.yml", "e2e-tests.yml"] {
        // When their cache steps are read, Then each configures the shared cache without restoring an the build engine archive
        let workflow = read(&format!("workflows/{path}"));
        assert!(workflow.contains("uses: ./.github/actions/configure-cache"), "{path}");
        assert!(!workflow.contains("uses: ./.github/actions/nx-cache"), "{path}");
        assert!(!workflow.contains("path: .nx/cache"), "{path}");
    }
    // Along the nested calls, only browser and Android tests use the reusable workflow and grant its permissions.
    let workflow = read("workflows/ci-compiled-graph.yml");
    let docs = yaml_rust2::YamlLoader::load_from_str(&workflow).unwrap();
    let jobs = &docs[0]["jobs"];
    let mut callers = Vec::new();
    for (name, job) in jobs.as_hash().unwrap() {
        if job["uses"].as_str() != Some("./.github/workflows/e2e-tests.yml") { continue; }
        let platform = name.as_str().unwrap();
        callers.push(platform);
        assert_eq!(job["with"]["platform"].as_str(), Some(platform));
        assert_eq!(job["with"]["job"].as_str(), Some("${{ matrix.job }}"));
        assert_eq!(job["permissions"]["actions"].as_str(), Some("read"));
        assert_eq!(job["permissions"]["contents"].as_str(), Some("read"));
        assert_eq!(job["permissions"]["id-token"].as_str(), Some("write"));
        assert_eq!(job["needs"].as_str(), Some("setup"), "{platform} starts beside its build");
    }
    callers.sort();
    assert_eq!(callers, ["android", "browser"]);
    // The browser consumes the artifact uploaded by this run's separate export job, never a skipped test invocation.
    assert!(jobs["web-export"]["uses"].is_badvalue());
    let artifact = jobs["browser"]["with"]["export_artifact"].as_str().unwrap();
    let upload = jobs["web-export"]["steps"].as_vec().unwrap().iter()
        .find(|s| s["uses"].as_str().is_some_and(|u| u.starts_with("actions/upload-artifact@"))).unwrap();
    assert_eq!(upload["with"]["name"].as_str(), Some(artifact));
    assert_eq!(upload["with"]["path"].as_str(), Some("frontend/mla-tamagui/dist"));
    assert_eq!(upload["with"]["if-no-files-found"].as_str(), Some("error"));
    let reusable = yaml_rust2::YamlLoader::load_from_str(&read("workflows/e2e-tests.yml")).unwrap();
    let download = reusable[0]["jobs"]["e2e-tests"]["steps"].as_vec().unwrap().iter()
        .find(|s| s["with"]["name"].as_str() == Some("${{ inputs.export_artifact }}") && s["uses"].as_str().is_some_and(|u| u.starts_with("actions/download-artifact@"))).unwrap();
    assert!(download["with"]["run-id"].is_badvalue(), "the web export comes from this run");
    assert!(download["if"].as_str().unwrap().contains("inputs.platform == 'browser'"));
    assert!(download["continue-on-error"].is_badvalue());
    let steps = reusable[0]["jobs"]["e2e-tests"]["steps"].as_vec().unwrap();
    let export = steps.iter().find(|step| step["uses"].as_str() == Some("./.github/actions/web-export")).unwrap();
    assert!(export["if"].as_str().unwrap().contains("inputs.export_artifact == ''"));
    let plan = steps.iter().find(|step| step["with"]["name"].as_str() == Some("test-plan")).unwrap();
    assert!(plan["uses"].as_str().unwrap().starts_with("actions/download-artifact@"));
    assert!(plan["with"]["run-id"].is_badvalue());
    // Both dependency stores have one writer in setup and an exact GitHub Actions restore.
    let setup = read("actions/hosted-setup/action.yml");
    assert!(setup.contains("uses: ./.github/actions/package-cache"));
    let packages = read("actions/package-cache/action.yml");
    assert!(packages.contains("actions/cache/restore@") && packages.contains("actions/cache/save@"));
    let setup_steps = jobs["setup"]["steps"].as_vec().unwrap();
    for manager in ["cargo", "pnpm"] {
        let modes: Vec<_> = setup_steps.iter().filter(|step| step["with"]["manager"].as_str() == Some(manager))
            .filter_map(|step| step["with"]["mode"].as_str()).collect();
        assert_eq!(modes, ["restore", "save"], "{manager}");
    }
}

/// The build a group of jobs waits for: the group, the job that makes the build, and the input that names its artifact.
const BUILDS: [(&str, &str, &str); 2] = [("browser", "web-export", "export_artifact"), ("android", "eas-android", "eas_pointer_artifact")];

#[test]
fn given_the_groups_the_planner_writes_when_the_workflow_is_read_then_each_has_a_job_that_runs_its_matrix_and_the_gate_waits_for_every_job() {
    // Given a run in which nothing has to run, whose step outputs still name every group of jobs
    let w = Workspace::new("wf-flow-groups-", vec![]);
    let planned = w.wf(&["ci", "plan", "jobs", "--db-file", &w.path("none.sqlite"), "--step-outputs"], &[("GITHUB_OUTPUT", w.path("gh-output")), ("WF_CACHE_DEFAULT", "blob".into()), ("WF_BLOB_CACHE", "off".into())]);
    assert_eq!(planned.exit_code, 0, "{}{}", planned.stdout, planned.stderr);
    let outputs = w.read("gh-output");
    let groups: Vec<&str> = outputs.lines().filter_map(|line| line.split_once("_matrix=")).map(|(group, _)| group).collect();
    assert_eq!(groups.len(), 3, "{outputs}");

    // When the hand-written workflow is read
    let text = std::fs::read_to_string(crate::support::repo_root().join(".github/workflows/ci-compiled-graph.yml")).unwrap();
    let workflow = yaml_rust2::YamlLoader::load_from_str(&text).unwrap().remove(0);
    let jobs = &workflow["jobs"];
    let needs = |job: &str| -> Vec<String> {
        let needs = &jobs[job]["needs"];
        needs.as_str().map(|one| vec![one.to_string()]).unwrap_or_else(|| needs.as_vec().into_iter().flatten().filter_map(|need| need.as_str().map(str::to_string)).collect())
    };

    // Then the setup job hands on both outputs of each group, and one job starts for each entry of its matrix
    for group in &groups {
        for output in [group.to_string(), format!("{group}_matrix")] {
            assert_eq!(jobs["setup"]["outputs"][output.as_str()].as_str(), Some(format!("${{{{ steps.plan.outputs.{output} }}}}").as_str()));
        }
        let job = &jobs[*group];
        assert_eq!(job["strategy"]["matrix"].as_str(), Some(format!("${{{{ fromJSON(needs.setup.outputs.{group}_matrix) }}}}").as_str()), "{group}");
        assert_eq!(job["if"].as_str(), Some(format!("needs.setup.outputs.{group} == 'true'").as_str()), "{group}");
        assert_eq!(needs(group), ["setup"], "{group}");
    }

    // And each build starts with the run, uploads what its group is given, and is waited for by the name it has in the run
    let e2e = std::fs::read_to_string(crate::support::repo_root().join(".github/workflows/e2e-tests.yml")).unwrap();
    let e2e = yaml_rust2::YamlLoader::load_from_str(&e2e).unwrap().remove(0);
    let is = |step: &yaml_rust2::Yaml, action: &str| step["uses"].as_str().is_some_and(|uses| uses.starts_with(action));
    for (group, build, input) in BUILDS {
        assert!(needs(build).is_empty() && jobs[build]["if"].is_badvalue(), "{build} starts beside setup");
        let artifact = &jobs[group]["with"][input];
        assert!(jobs[build]["steps"].as_vec().unwrap().iter().any(|step| is(step, "actions/upload-artifact@") && step["with"]["name"] == *artifact), "{build} uploads {artifact:?}");
        let wait = e2e["jobs"]["e2e-tests"]["steps"].as_vec().unwrap().iter()
            .find(|step| is(step, "./.github/actions/await-artifact") && step["with"]["name"].as_str() == Some(&format!("${{{{ inputs.{input} }}}}"))).unwrap_or_else(|| panic!("no wait for {input}"));
        assert_eq!(wait["with"]["from"], jobs[build]["name"], "{build}");
    }

    // And the gate and the report wait for every other job, except the dashboard, which publishes what the report wrote, and an advisory job, which nothing waits for
    assert_eq!(needs("dashboard"), ["setup", "ci-report"]);
    let (advisory, others): (Vec<&str>, Vec<&str>) = jobs.as_hash().unwrap().keys().filter_map(|name| name.as_str())
        .filter(|name| !["ci-gate", "ci-report", "dashboard"].contains(name))
        .partition(|name| jobs[*name]["continue-on-error"].as_bool() == Some(true));
    assert_eq!(advisory, ["review"]);
    assert!(jobs.as_hash().unwrap().keys().all(|name| !needs(name.as_str().unwrap()).contains(&"review".to_string())));
    for last in ["ci-gate", "ci-report"] {
        let waits_for = needs(last);
        assert!(others.iter().all(|job| waits_for.contains(&job.to_string())), "{last} waits for {waits_for:?}, the run has {others:?}");
    }
}

#[test]
fn given_a_run_that_is_still_testing_when_newer_pushes_arrive_then_they_wait_for_it_and_nothing_cancels_it() {
    // Given the workflow of a push
    let text = std::fs::read_to_string(crate::support::repo_root().join(".github/workflows/ci-compiled-graph.yml")).unwrap();
    let workflow = yaml_rust2::YamlLoader::load_from_str(&text).unwrap().remove(0);

    // When GitHub is told what to do with a second run of the branch, then it queues it
    let queue = &workflow["concurrency"];
    assert_eq!((queue["group"].as_str(), queue["cancel-in-progress"].as_bool()), (Some("ci-${{ github.ref }}"), Some(false)));
    // And no step cancels a run itself
    assert!(!text.contains("/cancel"));

    // And a run cancelled by hand still closes its gate and keeps what it measured
    let unstoppable: Vec<&str> = workflow["jobs"].as_hash().unwrap().iter().filter(|(_, job)| job["if"].as_str().is_some_and(|when| when.contains("always()"))).filter_map(|(name, _)| name.as_str()).collect();
    assert_eq!(unstoppable, ["ci-report", "ci-gate"]);
}

#[test]
fn given_the_steps_the_dashboard_counts_as_build_and_tests_when_the_workflows_are_read_then_each_is_a_step_of_one() {
    // Given the step names the run pages tell build and test time apart from setup by
    let named = ci_database::run_pages::BUILDS.iter().chain(&ci_database::run_pages::TESTS);
    // When the workflows' steps are read
    let read = |file: &str| std::fs::read_to_string(crate::support::repo_root().join(".github/workflows").join(file)).unwrap();
    let steps = read("ci-compiled-graph.yml") + &read("e2e-tests.yml");
    // Then no step was renamed without the page knowing
    let gone: Vec<_> = named.filter(|step| !steps.contains(&format!("- name: {step}\n"))).collect();
    assert!(gone.is_empty(), "{gone:?}");
}
