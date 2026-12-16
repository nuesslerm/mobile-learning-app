use crate::support::repo_root;
use yaml_rust2::{Yaml, YamlLoader};

fn workflow(file: &str) -> Yaml {
    let text = std::fs::read_to_string(repo_root().join(".github/workflows").join(file)).unwrap();
    YamlLoader::load_from_str(&text).unwrap().into_iter().next().unwrap()
}

#[test]
fn given_an_android_release_when_eas_finishes_then_its_result_is_passed_to_the_device_job() {
    let pipeline = workflow("pipeline.yml");
    let android = &pipeline["jobs"]["android-e2e-tests"];
    let needs = android["needs"].as_vec().expect("Android job dependencies");
    assert!(needs.iter().any(|job| job.as_str() == Some("eas-update-e2e")));
    assert!(android["if"].as_str().unwrap().contains("!cancelled()"));
    assert_eq!(android["with"]["eas_update"].as_str(), Some("${{ inputs.ship && needs.eas-update-e2e.result || '' }}"));
}

#[test]
fn given_a_completed_eas_job_when_a_device_test_is_configured_then_it_downloads_the_pointer_from_that_run() {
    let pipeline = workflow("pipeline.yml");
    let upload = pipeline["jobs"]["eas-update-e2e"]["steps"].as_vec().unwrap().iter()
        .find(|step| step["uses"].as_str().is_some_and(|action| action.starts_with("actions/upload-artifact@"))
            && step["with"]["path"].as_str() == Some("${{ runner.temp }}/eas-pointer"))
        .expect("EAS pointer upload");
    let artifact = upload["with"]["name"].as_str().expect("EAS pointer artifact name");
    let e2e = workflow("e2e-tests.yml");
    assert_eq!(e2e["on"]["workflow_call"]["inputs"]["artifact_suffix"]["default"].as_str(), Some(""));
    let android = &e2e["jobs"]["e2e-tests"];
    assert_eq!(android["env"]["WF_EAS_UPDATE_RESULT"].as_str(), Some("${{ inputs.eas_update }}"));
    let download = android["steps"].as_vec().unwrap().iter()
        .find(|step| step["id"].as_str() == Some("eas_pointer")).expect("EAS pointer download");
    assert_eq!(download["if"].as_str(), Some("${{ inputs.eas_update == 'success' }}"));
    let expected = [artifact, "${{ inputs.artifact_suffix }}"].concat();
    assert_eq!(download["with"]["name"].as_str(), Some(expected.as_str()));
}
