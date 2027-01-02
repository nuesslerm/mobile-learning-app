use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn clis() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn executable(args: &[&str]) -> PathBuf {
    let out = Command::new(env!("CARGO")).args(args).arg("--message-format=json").current_dir(clis()).output().unwrap();
    assert!(out.status.success(), "cargo {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()).find_map(|m| m["executable"].as_str().map(PathBuf::from)).expect("cargo names the executable")
}

fn mimic(bin: &Path, args: &[&str], out_dir: Option<&Path>) -> (i32, Value) {
    let mut cmd = Command::new(bin);
    cmd.arg("mimic").args(args).stdin(Stdio::null());
    if let Some(dir) = out_dir {
        cmd.env("WF_TEST_OUTPUT_DIR", dir);
    }
    let out = cmd.output().unwrap_or_else(|e| panic!("{} could not start: {e}", bin.display()));
    let text = String::from_utf8_lossy(&out.stdout);
    (out.status.code().unwrap_or(-1), serde_json::from_str(&text).unwrap_or_else(|e| panic!("wf-mimic {args:?} printed no JSON ({e}): {text}")))
}

/// A target file naming the host's driver, and the same driver with a planted defect, as candidates of the set.
fn candidates(dir: &Path) -> String {
    let exe = executable(&["build", "--locked", "-p", "orca-map-mobile", "--example", "mimic_orca_bundle"]).display().to_string();
    let file = dir.join("candidates.toml");
    std::fs::write(&file, format!("[candidate.host]\ncommand = [{exe:?}]\n\n[candidate.defective]\ncommand = [{exe:?}, \"--tweak\"]\n")).unwrap();
    file.display().to_string()
}

/// The interactions the host has a counterpart of: those the corpus gives a parity row, which is what a replay proves.
fn replayed(set: &Path) -> Vec<String> {
    let text = std::fs::read_to_string(set.join("interactions.jsonl")).unwrap();
    text.lines().map(|l| serde_json::from_str::<Value>(l).unwrap()).filter(|i| i.get("row").is_some()).map(|i| i["id"].as_str().unwrap().to_string()).collect()
}

#[test]
fn given_the_recorded_windows_when_the_host_serves_them_then_every_window_is_clean_and_a_defective_host_is_found() {
    // Given the recorded set and the interactions that name a parity row
    let (set, dir) = (orca_map_mobile::testing::set_dir(), tempfile::tempdir().unwrap());
    let interactions = replayed(&set);
    let (set_arg, only) = (set.display().to_string(), interactions.join(","));
    let target = candidates(dir.path());
    let bin = std::env::var_os("WF_MIMIC_BIN")
        .map(PathBuf::from)
        .unwrap_or_else(|| executable(&["build", "--locked", "-p", "wf-mimic", "--bin", "wf-mimic"]));
    // When the host serves them as suite of a test run
    let (code, clean) = mimic(&bin, &["replay", &set_arg, "--target", &target, "--candidate", "host", "--only", &only, "--suite", "wf-mimic-orca-mobile-bundle"], Some(dir.path()));
    // Then each is clean, and the run's trace names the row, the clean diff and that the cassette is a recording of the reference
    assert_eq!((code, clean["severity"].clone()), (0, json!("none")), "{clean}");
    assert_eq!(clean["summary"]["total"].as_u64(), Some(interactions.len() as u64), "{clean}");
    let trace: Value = serde_json::from_str(&std::fs::read_to_string(dir.path().join("wf-mimic-orca-mobile-bundle/trace.json")).unwrap()).unwrap();
    let test = &trace["tests"][0];
    assert_eq!(test["cassette"], "recorded");
    assert!(test["calls"].as_array().unwrap().iter().all(|c| c["diff"] == "clean" && c["rows"].as_array().is_some_and(|r| r.len() == 1)), "{trace}");
    // And a host that forgets the end of an asset is found, which shows the replay reached it
    let (code, bad) = mimic(&bin, &["replay", &set_arg, "--target", &target, "--candidate", "defective", "--only", &only], None);
    assert_eq!((code, bad["severity"].clone()), (1, json!("drift")), "{bad}");
}
