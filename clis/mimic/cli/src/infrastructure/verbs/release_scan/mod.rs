use std::os::unix::process::CommandExt;

use wf_kit::args::{parse_spec, Positional, Spec};

use super::{fail, finish};

const SPEC: Spec = Spec {
    values: &["app", "artifact", "interactions"],
    positional: Positional::None,
    ..Spec::NONE
};

pub(super) fn run(args: &[String]) -> Option<i32> {
    let parsed = parse_spec(args, &SPEC)?;
    let next = "wf mimic scan-release --app conductor|orca|t3 --artifact <path>";
    let Some(app @ ("conductor" | "orca" | "t3")) = parsed.val("app") else {
        return finish("mimic-release-scan/1", Err(fail("choose conductor, orca or t3", next)));
    };
    let Some(artifact) = parsed.val("artifact") else {
        return finish("mimic-release-scan/1", Err(fail("provide a release artifact", next)));
    };
    let error = crate::infrastructure::child_env::command("python3")
        .args(["-c", include_str!("scan.py"), app, artifact])
        .args(parsed.values("interactions"))
        .exec();
    finish("mimic-release-scan/1", Err(fail(error.to_string(), "install Python 3.11 or later")))
}
