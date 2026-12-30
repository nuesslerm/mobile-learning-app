use crate::support::repo_root;
use yaml_rust2::{Yaml, YamlLoader};

fn job(file: &str, name: &str) -> Yaml {
    let text = std::fs::read_to_string(repo_root().join(".github/workflows").join(file)).unwrap();
    YamlLoader::load_from_str(&text).unwrap().remove(0)["jobs"][name].clone()
}

fn steps<'a>(job: &'a Yaml, action: &str) -> Vec<&'a Yaml> {
    job["steps"].as_vec().unwrap().iter().filter(|step| step["uses"].as_str().is_some_and(|uses| uses.starts_with(action))).collect()
}

#[test]
fn given_the_browser_and_android_tests_when_they_start_then_each_waits_for_what_the_build_job_of_its_run_uploads() {
    // Given the two jobs that build something the tests load, and the shared workflow that runs the tests
    let e2e = job("e2e-tests.yml", "e2e-tests");
    for (builder, tests, input) in [("web-export", "browser", "export_artifact"), ("eas-android", "android", "eas_pointer_artifact")] {
        let (builder, tests) = (job("ci-compiled-graph.yml", builder), job("ci-compiled-graph.yml", tests));
        // When the tests' job is told which artifact to load, Then the build job uploads one of that name
        let artifact = tests["with"][input].as_str().unwrap();
        assert!(steps(&builder, "actions/upload-artifact@").iter().any(|step| step["with"]["name"].as_str() == Some(artifact)), "{artifact}");
        // And the tests start beside that build and wait for the artifact of the job of that name before they download it
        assert_eq!(tests["needs"].as_str(), Some("setup"));
        let named = format!("${{{{ inputs.{input} }}}}");
        let position = |action: &str| e2e["steps"].as_vec().unwrap().iter().position(|step| step["uses"].as_str().is_some_and(|uses| uses.starts_with(action)) && step["with"]["name"].as_str() == Some(&named)).unwrap();
        let (waits, downloads) = (position("./.github/actions/await-artifact"), position("actions/download-artifact@"));
        assert!(waits < downloads, "{input}");
        assert_eq!(e2e["steps"][waits]["with"]["from"], builder["name"]);
    }
}

#[test]
fn given_an_update_this_run_published_when_a_device_test_is_configured_then_only_that_commits_update_is_accepted() {
    let e2e = job("e2e-tests.yml", "e2e-tests");
    assert_eq!(e2e["env"]["WF_EAS_UPDATE_RESULT"].as_str(), Some("${{ inputs.eas_pointer_artifact != '' && 'success' || '' }}"));
}

/// Runs the action's wait with a `gh` that answers the artifact count per read (the last one repeats) and one job status.
fn await_artifact(counts: &str, job_status: &str) -> (bool, String) {
    let text = std::fs::read_to_string(repo_root().join(".github/actions/await-artifact/action.yml")).unwrap();
    let action = YamlLoader::load_from_str(&text).unwrap().remove(0);
    let wait = action["runs"]["steps"][0]["run"].as_str().unwrap();
    let home = tempfile::tempdir().unwrap();
    let stubs = home.path().join("bin");
    std::fs::create_dir_all(&stubs).unwrap();
    let gh = r#"case "$*" in
  *artifacts*) read -r n < "$HOME/reads" 2> /dev/null || n=0; echo $((n + 1)) > "$HOME/reads"
    set -- $COUNTS; [ "$n" -lt "$#" ] || n=$(($# - 1)); shift "$n"; echo "$1" ;;
  *jobs*) echo "$JOB_STATUS" ;;
esac
"#;
    for (name, body) in [("gh", gh), ("sleep", "exit 0\n")] {
        let path = stubs.join(name);
        std::fs::write(&path, format!("#!/bin/bash\n{body}")).unwrap();
        std::fs::set_permissions(&path, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    }
    let output = waits::output(std::process::Command::new("/bin/bash").args(["-eo", "pipefail", "-c", wait]).env_clear()
        .env("PATH", format!("{}:/usr/bin:/bin", stubs.display())).env("HOME", home.path()).env("GITHUB_WORKSPACE", repo_root())
        .env("GITHUB_REPOSITORY", "owner/repo").env("GITHUB_RUN_ID", "1").env("ARTIFACT", "clis").env("FROM", "setup")
        .env("COUNTS", counts).env("JOB_STATUS", job_status), std::time::Duration::from_secs(30)).unwrap();
    (output.status.success(), String::from_utf8_lossy(&output.stdout).into_owned())
}

#[test]
fn given_an_artifact_list_that_misses_the_artifact_once_seen_when_a_job_waits_for_it_then_the_sighting_stands() {
    // Given a build job still running, whose artifact shows on the second read and is missing again on the third (run 52814193292)
    // When a job waits for the artifact
    let (ok, said) = await_artifact("0 1 0", "in_progress");
    // Then it goes on with the artifact it saw
    assert!(ok, "{said}");
}

#[test]
fn given_a_build_job_that_ended_when_a_job_waits_for_its_artifact_then_only_a_listed_artifact_lets_it_go_on() {
    // Given a build job that ended, When its artifact shows only on the read after that, Then the waiting job goes on
    let (ok, said) = await_artifact("0 1", "completed");
    assert!(ok, "{said}");
    // When the artifact is never listed, Then the waiting job fails and names the job and the artifact
    let (ok, said) = await_artifact("0", "completed");
    assert!(!ok && said.contains("the job setup ended without the artifact clis"), "{said}");
}
