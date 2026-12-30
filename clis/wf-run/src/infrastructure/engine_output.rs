//! What the build engine (Nx) prints while it runs targets, read back from a job's output.

#[derive(Debug, PartialEq, Eq)]
pub struct Header {
    /// `project:target`.
    pub target: String,
    /// It was not run: its output came from the cache.
    pub replayed: bool,
}

/// The line a target's output starts with, `> nx run app:"test:unit"  [local cache]`: a target with a colon is quoted.
pub fn header(line: &str) -> Option<Header> {
    let rest = line.trim_start_matches(|c: char| !c.is_alphanumeric()).strip_prefix("nx run ")?;
    let (target, note) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
    Some(Header { target: target.replace('"', ""), replayed: note.trim_start().starts_with('[') && note.contains("cache") })
}

/// The regular expression of the lines that say targets failed, without saying why.
pub const FAILED: &str = r"^NX .*\bfailed\b|^Failed tasks:$";

/// The headlines around the list of failed targets.
pub fn is_headline(line: &str) -> bool {
    line == "Failed tasks:" || line.starts_with("NX ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_the_line_a_target_starts_with_when_read_then_its_name_and_whether_it_was_replayed_come_out() {
        for (line, target, replayed) in [
            ("> nx run crate-x:cargo-flow", "crate-x:cargo-flow", false),
            ("> nx run crate-x:cargo-flow  [local cache]", "crate-x:cargo-flow", true),
            ("> nx run app:\"test:unit\"  [remote cache]", "app:test:unit", true),
        ] {
            assert_eq!(header(line), Some(Header { target: target.into(), replayed }));
        }
        assert_eq!(header("crate-x: test a ... ok"), None);
    }
}
