use serde_json::{json, Value};
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::time::Duration;
use wf_kit::args::{parse_spec, Positional, Spec};

const SPEC: Spec = Spec { values: &["crate", "manifest"], positional: Positional::None, ..Spec::NONE };
const SUITE: &str = "deployed_verification";
const ARTIFACTS: &str = ".agents/tmp/deployment-probes";
pub(crate) const BUILD_TARGET_PREFIX: &str = "cargo-build-deployment-probe-";

pub(crate) fn executable(name: &str) -> Option<PathBuf> {
    (!name.is_empty() && name.bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_')))
        .then(|| Path::new(ARTIFACTS).join(name))
}

pub(crate) fn prepare(args: &[String]) -> Option<i32> {
    let args = parse_spec(args, &SPEC)?;
    let root = super::e2e_tests::repo();
    let result = match (args.val("crate"), args.val("manifest")) {
        (Some(name), Some(manifest)) => compile(&root, name, manifest),
        _ => Err("deployment probe preparation requires --crate and --manifest".to_string()),
    };
    match result {
        Ok(path) => {
            println!("{}", json!({"ok": true, "executable": path}));
            Some(0)
        }
        Err(error) => {
            println!("{}", json!({"ok": false, "error": error}));
            Some(1)
        }
    }
}

fn compile(root: &Path, name: &str, manifest: &str) -> Result<PathBuf, String> {
    let path = executable(name).ok_or("invalid probe crate name")?;
    if std::env::var_os("RUSTC_WRAPPER").as_deref().and_then(|wrapper| Path::new(wrapper).file_name()).is_none_or(|wrapper| wrapper != "sccache") {
        return Err("prepare deployment probes through the Nx and sccache lane".to_string());
    }
    let mut cargo = Command::new("cargo");
    cargo.current_dir(root).args(["test", "--locked", "-p", name, "--test", SUITE, "--no-run", "--manifest-path", manifest, "--message-format=json"]);
    let output = waits::output(&mut cargo, Duration::from_secs(600)).map_err(|error| format!("cannot prepare {name}: {error}"))?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let messages = stdout.lines().filter_map(|line| serde_json::from_str::<Value>(line).ok());
    if !output.status.success() {
        let diagnostics = messages.filter_map(|message| message["message"]["rendered"].as_str().map(str::to_string)).collect::<Vec<_>>().join("\n");
        return Err(format!("cargo test --no-run failed for {name}: {}\n{diagnostics}", String::from_utf8_lossy(&output.stderr)));
    }
    let candidates: Vec<_> = messages
        .filter(|message| message["reason"] == "compiler-artifact" && message["target"]["name"] == SUITE && message["profile"]["test"] == true)
        .filter_map(|message| message["executable"].as_str().map(PathBuf::from))
        .collect();
    let [built] = candidates.as_slice() else {
        return Err(format!("{name}: expected one {SUITE} executable, found {}", candidates.len()));
    };
    let destination = root.join(&path);
    let directory = destination.parent().expect("probe artifacts have a directory");
    std::fs::create_dir_all(directory).map_err(|error| format!("{}: {error}", directory.display()))?;
    let file = tempfile::NamedTempFile::new_in(directory).map_err(|error| format!("{}: {error}", directory.display()))?;
    std::fs::copy(root.join(built), file.path()).map_err(|error| format!("{}: {error}", built.display()))?;
    file.persist(&destination).map_err(|error| format!("{}: {error}", destination.display()))?;
    Ok(path)
}

pub(crate) fn observe(root: &Path, test: &Value, revisions: &str) -> Result<bool, String> {
    let name = test["crate"].as_str().ok_or("deployment probe has no crate")?;
    let task = test["nxTask"].as_str().and_then(|task| task.split_once(':')).ok_or("deployment probe has no Nx task")?;
    if task.1.strip_prefix(BUILD_TARGET_PREFIX) != Some(name) {
        return Err(format!("invalid preparation target for {name}"));
    }
    let binary = executable(name).ok_or("invalid probe crate name")?;
    let dir = Path::new(test["dir"].as_str().ok_or("deployment probe has no working directory")?);
    if dir.components().any(|component| !matches!(component, Component::Normal(_))) {
        return Err(format!("invalid working directory for {name}"));
    }
    let binary = root.join(binary);
    let mut command = Command::new(&binary);
    command.current_dir(root.join(dir)).args(["--ignored", "--test-threads=1"]).env("WF_EXPECTED_REVISIONS", revisions);
    let output = waits::output(&mut command, Duration::from_secs(600)).map_err(|error| format!("{}: {error}", binary.display()))?;
    if !output.stdout.is_empty() {
        wf_kit::wf_err!("{}", String::from_utf8_lossy(&output.stdout));
    }
    if !output.stderr.is_empty() {
        wf_kit::wf_err!("{}", String::from_utf8_lossy(&output.stderr));
    }
    Ok(output.status.success())
}
