//! The e2e Nx targets are `cache: true`; the e2e workflow has to carry the Nx cache between runs for that to mean anything.
use crate::support::repo_root;
use std::process::Command;

fn read(path: &str) -> String {
    std::fs::read_to_string(repo_root().join(path)).unwrap_or_else(|e| panic!("{path} is readable: {e}"))
}

#[test]
fn the_e2e_workflow_requires_blob_cache_before_it_probes_for_cached_results() {
    // Given the hosted E2E workflow
    let text = read(".github/workflows/e2e-tests.yml");
    let docs = yaml_rust2::YamlLoader::load_from_str(&text).unwrap();
    let workflow = &docs[0];
    // When the cache configuration and replay probe steps are read
    let steps = workflow["jobs"]["e2e-tests"]["steps"].as_vec().unwrap();
    let cache = steps.iter().position(|s| s["uses"].as_str() == Some("./.github/actions/azure-nx-cache")).unwrap();
    let probe = steps.iter().position(|s| s["name"].as_str() == Some("Which e2e tests")).unwrap();
    let step = &steps[cache];
    // Then the default shared cache is configured before the probe, with no conditional or permissive failure path
    assert!(cache < probe);
    assert!(step["if"].is_badvalue());
    assert!(step["continue-on-error"].is_badvalue() || step["continue-on-error"] == yaml_rust2::Yaml::Boolean(false));
    assert_eq!(step["with"]["driver"].as_str(), Some("${{ fromJSON(inputs.cache_drivers).nx.driver }}"));
    assert_eq!(step["with"]["sccache-driver"].as_str(), Some("${{ fromJSON(inputs.cache_drivers).sccache }}"));
    for event in ["workflow_call", "workflow_dispatch"] {
        let inputs = &workflow["on"][event]["inputs"];
        let drivers: serde_json::Value = serde_json::from_str(inputs["cache_drivers"]["default"].as_str().unwrap()).unwrap();
        assert_eq!(drivers["nx"]["driver"], "blob");
        assert_eq!(drivers["sccache"], "blob");
        assert!(inputs["fresh"].is_badvalue(), "the workflow has no cache-bypass input");
    }
    assert!(steps[probe]["run"].as_str().unwrap().contains("wf test run $select --probe"));
}

/// The command of an e2e target the way the generator writes it, for a test `probe` on `platform` in a scratch workspace.
fn e2e_command(platform: &str) -> String {
    let dir = tempfile::tempdir().expect("a scratch workspace");
    std::fs::create_dir_all(dir.path().join("e2e")).unwrap();
    std::fs::write(dir.path().join("e2e/probe.lua"), format!("--[[---\nplatform: {platform}\nfeatures: *\n---]]\nprint('x')\n")).unwrap();
    let script = format!(
        "const g = require({:?}); const [, fn] = g.createNodesV2; const out = fn(['e2e/probe.lua'], {{}}, {{ workspaceRoot: {:?} }}); const p = Object.values(out[0][1].projects)[0]; process.stdout.write(JSON.stringify({{ target: p.targets['e2e-{platform}'] }}));",
        repo_root().join("tooling/nx/lua.ts"),
        dir.path()
    );
    let out = Command::new("node").arg("-e").arg(script).output().expect("node runs");
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["target"]["cache"], true, "{v}");
    assert!(v["target"]["outputs"][0].as_str().unwrap().contains(".e2e-results/"), "{v}");
    v["target"]["options"]["command"].as_str().unwrap().to_string()
}

fn run_target(command: &str, wf_exit: i32) -> (bool, bool) {
    let dir = tempfile::tempdir().expect("a scratch dir");
    let bin = dir.path().join("wf");
    // the run's own summary is what the target copies out as its cached output
    std::fs::write(&bin, format!("#!/bin/bash\nmkdir -p \"$WF_E2E_OUT/probe\"\necho '{{}}' > \"$WF_E2E_OUT/probe/summary.json\"\nexit {wf_exit}\n")).unwrap();
    std::fs::set_permissions(&bin, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    let status = Command::new("/bin/bash")
        .arg("-c")
        .arg(command)
        .current_dir(dir.path())
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("WF_E2E_BIN", &bin)
        .env("WF_E2E_OUT", dir.path().join("out"))
        .env("WF_E2E_SHA", "abc")
        .env("WF_E2E_FLAGS", "")
        .status()
        .expect("bash runs");
    (status.success(), dir.path().join(".e2e-results/android/probe.json").exists())
}

#[test]
fn a_failed_e2e_test_leaves_no_result_and_a_failing_exit_so_nx_never_caches_it_and_a_passed_one_does() {
    // Given the target the generator writes for an Android test
    let command = e2e_command("android");

    // When the test fails
    let (ok, wrote) = run_target(&command, 1);

    // Then the target exits non-zero (Nx stores only exit 0) and no result file exists to store
    assert!((ok, wrote) == (false, false), "ok={ok} wrote={wrote}");

    // And when the test passes, the result is written and the target succeeds
    let (ok, wrote) = run_target(&command, 0);
    assert!(ok && wrote, "ok={ok} wrote={wrote}");
}
