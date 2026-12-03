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

#[cfg(test)]
mod tests {
    use super::check;

    #[test]
    fn given_a_plain_ref_and_tag_when_checked_then_they_are_safe() {
        assert_eq!(check("refs/heads/dev", Some("v1.2.3-rc.1")), Ok(()));
        assert_eq!(check("abc123", None), Ok(()));
    }

    #[test]
    fn given_a_ref_with_a_shell_character_when_checked_then_it_is_refused_and_quoted() {
        assert_eq!(check("dev; rm -rf /", None), Err("unsafe ref: \"dev; rm -rf /\"".to_string()));
    }

    #[test]
    fn given_a_tag_that_is_too_long_or_holds_a_slash_when_checked_then_it_is_refused() {
        assert!(check("dev", Some(&"a".repeat(129))).is_err());
        assert_eq!(check("dev", Some("a/b")), Err("unsafe tag: \"a/b\"".to_string()));
    }
}
