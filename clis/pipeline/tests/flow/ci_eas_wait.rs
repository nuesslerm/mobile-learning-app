use crate::support::{create_stub, repo_root};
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

#[test]
fn given_a_list_that_lags_behind_when_a_job_waits_for_an_artifact_then_seeing_it_once_or_a_little_late_is_enough() {
    // Given a GitHub whose artifact list answers in turn, and a building job that is still running or has ended
    let script = std::fs::read_to_string(repo_root().join(".github/actions/await-artifact/action.yml")).unwrap();
    let script = YamlLoader::load_from_str(&script).unwrap().remove(0)["runs"]["steps"][0]["run"].as_str().unwrap().to_string();
    let waited = |counts: &str, job: &str, within: &str| {
        let script = script.replace("--within 30s --every 5s", &format!("--within {within} --every 100ms"));
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("counts"), counts).unwrap();
        let gh = "case \"$*\" in\n  */artifacts*) head -n 1 \"$COUNTS\"; tail -n +2 \"$COUNTS\" > \"$COUNTS.next\"; mv \"$COUNTS.next\" \"$COUNTS\" ;;\n  *) echo \"$JOB\" ;;\nesac\n";
        create_stub(&dir.path().join("gh"), gh);
        let path = format!("{}:{}", dir.path().display(), std::env::var("PATH").unwrap());
        let env = [("PATH", path.as_str()), ("COUNTS", dir.path().join("counts").to_str().unwrap()), ("JOB", job), ("GITHUB_WORKSPACE", repo_root().to_str().unwrap()), ("GITHUB_REPOSITORY", "o/r"), ("GITHUB_RUN_ID", "1"), ("ARTIFACT", "clis"), ("FROM", "setup")].map(|(key, value)| (key.to_string(), value.to_string()));
        std::process::Command::new("bash").args(["-eo", "pipefail", "-c", &script]).envs(env).output().unwrap()
    };

    // When it is listed once and then left out, or only listed after its job ended
    // Then the wait succeeds, and it fails only when the job ended and the artifact never came
    assert!(waited("1\n0\n0\n", "in_progress", "30s").status.success());
    assert!(waited("0\n0\n1\n", "completed", "30s").status.success());
    let never = waited("0\n", "completed", "1s");
    assert!(!never.status.success() && String::from_utf8_lossy(&never.stdout).contains("the job setup ended without the artifact clis"), "{never:?}");
}
