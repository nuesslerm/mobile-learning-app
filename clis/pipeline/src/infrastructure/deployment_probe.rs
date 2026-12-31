use serde_json::json;
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::time::Duration;
use wf_kit::args::{parse_spec, Positional, Spec};

const SPEC: Spec = Spec { values: &["crate", "manifest"], positional: Positional::None, ..Spec::NONE };
const SUITE: &str = "deployed_verification";
const ARTIFACTS: &str = ".agents/tmp/deployment-probes";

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
    if std::env::var_os("RUSTC_WRAPPER").as_deref().and_then(|wrapper| Path::new(wrapper).file_name()).is_none_or(|wrapper| wrapper != build_cache::cache::COMPILER_WRAPPER) {
        return Err("the test is compiled through the compiler cache only: run wf test deployed".to_string());
    }
    let built = toolchain::compiler::test_executable(root, Path::new(manifest), name, SUITE)?;
    let destination = root.join(&path);
    let directory = destination.parent().expect("probe artifacts have a directory");
    std::fs::create_dir_all(directory).map_err(|error| format!("{}: {error}", directory.display()))?;
    let file = tempfile::NamedTempFile::new_in(directory).map_err(|error| format!("{}: {error}", directory.display()))?;
    std::fs::copy(root.join(&built), file.path()).map_err(|error| format!("{}: {error}", built.display()))?;
    file.persist(&destination).map_err(|error| format!("{}: {error}", destination.display()))?;
    Ok(path)
}

pub(crate) fn observe(root: &Path, test: &wf_run::Deployment, revisions: &str) -> Result<bool, String> {
    let name = test.name.as_str();
    let binary = executable(name).ok_or("invalid probe crate name")?;
    let dir = Path::new(&test.dir);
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
