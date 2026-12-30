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
