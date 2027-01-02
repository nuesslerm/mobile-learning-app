//! Replace the CLI process so interrupt signals reach the owner of the ledger.
use std::os::unix::process::CommandExt;

pub fn run(args: &[String]) -> Option<i32> {
    let root = wf_kit::root::repo_root();
    let error = std::process::Command::new("python3")
        .args(["-I", "-B"])
        .arg(root.join("clis/rca/src/infrastructure/experiment.py"))
        .env("WF_RUST_BUILD_TOOL", toolchain::compiler::BUILD_TOOL)
        .args(args)
        .exec();
    println!("{}", serde_json::json!({"ok":false,"error":error.to_string(),"next":"Install Python 3"}));
    Some(1)
}
