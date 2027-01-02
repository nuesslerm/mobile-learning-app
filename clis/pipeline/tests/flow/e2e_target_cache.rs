//! The e2e targets are `cache: true`; the e2e workflow has to carry the target cache between runs for that to mean anything.
use crate::support::repo_root;
use std::process::Command;

fn read(path: &str) -> String {
    std::fs::read_to_string(repo_root().join(path)).unwrap_or_else(|e| panic!("{path} is readable: {e}"))
}

#[test]
fn the_e2e_workflow_configures_the_shared_cache_before_it_runs_the_tests() {
    // Given the hosted E2E workflow
    let text = read(".github/workflows/e2e-tests.yml");
    let docs = yaml_rust2::YamlLoader::load_from_str(&text).unwrap();
    let workflow = &docs[0];
    // When the cache configuration and run steps are read
    let steps = workflow["jobs"]["e2e-tests"]["steps"].as_vec().unwrap();
    let cache = steps.iter().position(|s| s["uses"].as_str() == Some("./.github/actions/configure-cache")).unwrap();
    let run = steps.iter().position(|s| s["name"].as_str() == Some("Run the e2e tests")).unwrap();
    let step = &steps[cache];
    // Then the default shared cache is configured before the run, with no conditional or permissive failure path
    assert!(cache < run);
    assert!(step["if"].is_badvalue());
    assert!(step["continue-on-error"].is_badvalue() || step["continue-on-error"] == yaml_rust2::Yaml::Boolean(false));
    assert!(step["with"]["driver"].is_badvalue());
    assert!(step["with"]["sccache-driver"].is_badvalue());
    for event in ["workflow_call", "workflow_dispatch"] {
        let inputs = &workflow["on"][event]["inputs"];
        assert!(inputs["cache_drivers"].is_badvalue(), "the workflow uses the shared cache");
        assert!(inputs["fresh"].is_badvalue(), "the workflow has no cache-bypass input");
    }
}

/// The command of an e2e target the way the generator writes it, for a test `probe` on `platform` in a scratch workspace.
fn e2e_command(platform: &str) -> String {
    let dir = tempfile::tempdir().expect("a scratch workspace");
    std::fs::create_dir_all(dir.path().join("e2e")).unwrap();
    std::fs::write(dir.path().join("e2e/probe.lua"), format!("--[[---\nplatform: {platform}\nfeatures: *\n---]]\nprint('x')\n")).unwrap();
    let script = format!(
        "const g = require({:?}); const [, fn] = g.createNodesV2; const out = fn(['e2e/probe.lua'], {{}}, {{ workspaceRoot: {:?} }}); const p = Object.values(out[0][1].projects)[0]; process.stdout.write(JSON.stringify({{ target: p.targets['e2e-{platform}'] }}));",
        repo_root().join("tooling/build-engine/lua.ts"),
        dir.path()
    );
    let out = Command::new("node").arg("-e").arg(script).output().expect("node runs");
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["target"]["cache"], true, "{v}");
    assert!(v["target"]["outputs"][0].as_str().unwrap().contains(".e2e-results/"), "{v}");
    v["target"]["options"]["command"].as_str().unwrap().to_string()
}

/// Runs the target's command with a `wf` that leaves its summary where it is told to: whether it passed, whether it left a result, and what `wf` was asked.
fn run_target(command: &str, wf_exit: i32, env: &[(&str, &str)]) -> (bool, bool, String) {
    let dir = tempfile::tempdir().expect("a scratch dir");
    let bin = dir.path().join("wf");
    std::fs::write(&bin, format!("#!/bin/bash\necho \"$*\" > asked\nout=\"${{!#}}\"\nmkdir -p \"$out\"\necho '{{}}' > \"$out/summary.json\"\nexit {wf_exit}\n")).unwrap();
    std::fs::set_permissions(&bin, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    let mut child = Command::new("/bin/bash");
    child.arg("-c").arg(command).current_dir(dir.path()).env_clear().env("PATH", format!("{}:/usr/bin:/bin", dir.path().display())).envs(env.iter().copied());
    let status = child.status().expect("bash runs");
    let asked = std::fs::read_to_string(dir.path().join("asked")).unwrap_or_default().trim().to_string();
    (status.success(), dir.path().join(".e2e-results/android/probe.json").exists(), asked)
}

#[test]
fn a_failed_e2e_test_leaves_no_result_and_a_failing_exit_so_nx_never_caches_it_and_a_passed_one_does() {
    // Given the target the generator writes for an Android test
    let command = e2e_command("android");

    // When the test fails
    let (ok, wrote, _) = run_target(&command, 1, &[]);

    // Then the target exits non-zero (the build engine stores only exit 0) and no result file exists to store
    assert!((ok, wrote) == (false, false), "ok={ok} wrote={wrote}");

    // And when the test passes, the result is written and the target succeeds
    let (ok, wrote, asked) = run_target(&command, 0, &[]);
    assert!(ok && wrote, "ok={ok} wrote={wrote}");

    // And a person who runs it by hand has to name neither the commit nor a folder, which a job of CI does
    assert_eq!(asked, "test run probe --platform android --out .agents/tmp/device-runs/probe");
    let (_, _, asked) = run_target(&command, 0, &[("WF_E2E_SHA", "abc"), ("WF_E2E_OUT", "runs")]);
    assert_eq!(asked, "test run probe --platform android --sha abc --out runs/probe");
}
