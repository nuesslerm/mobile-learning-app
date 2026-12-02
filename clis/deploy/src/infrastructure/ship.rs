//! `wf ship`: `ship build` builds the images of an app in CI, `ship promote` points an app's `latest` at a tag, and `ship eas` publishes the
//! app to Expo as an EAS Update.
use crate::infrastructure::ci_build;

fn fail(message: &str) -> Option<i32> {
    wf_kit::wf_err!("wf: {message}");
    Some(1)
}

fn code(result: Result<Option<i32>, String>) -> Option<i32> {
    match result {
        Ok(code) => code,
        Err(message) => fail(&message),
    }
}

pub fn run(args: &[String]) -> Option<i32> {
    let (first, rest) = args.split_first()?;
    match first.as_str() {
        "eas" => crate::infrastructure::ship_eas::run(rest),
        "build" => code(ci_build::run(rest)),
        "promote" => code(ci_build::promote(rest)),
        _ => None,
    }
}

/// A full 40-character commit of this checkout: the image is labelled with it.
pub(crate) fn full_commit(reference: &str) -> Result<String, String> {
    let root = wf_kit::root::repo_root();
    let sha = wf_kit::proc::git_out(&root, &["rev-parse", "--verify", &format!("{reference}^{{commit}}")]).map(|o| o.trim().to_string()).ok_or_else(|| format!("{reference} is not a commit of this checkout"))?;
    if sha.len() == 40 { Ok(sha) } else { Err(format!("{reference} resolves to {sha}, not a full commit sha")) }
}
