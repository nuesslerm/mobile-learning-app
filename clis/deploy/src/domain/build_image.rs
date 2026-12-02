//! The safe-input check `wf ship build` and `promote` share. Pure: no I/O. Images are built by CI (`ci_build.rs`), never here.
use regex::Regex;

fn js_json_string(s: &str) -> String {
    serde_json::to_string(s).expect("string serializes")
}

/// An `Err` is the TypeScript's plain `Error` (unsafe input).
pub fn check(git_ref: &str, tag: Option<&str>) -> Result<(), String> {
    let safe_ref = Regex::new(r"^[A-Za-z0-9._/-]+$").unwrap();
    let safe_tag = Regex::new(r"^[A-Za-z0-9._-]{1,128}$").unwrap();
    if !safe_ref.is_match(git_ref) {
        return Err(format!("unsafe ref: {}", js_json_string(git_ref)));
    }
    match tag {
        Some(tag) if !safe_tag.is_match(tag) => Err(format!("unsafe tag: {}", js_json_string(tag))),
        _ => Ok(()),
    }
}
