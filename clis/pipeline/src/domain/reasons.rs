//! Why a target runs again: what changed since the last run that recorded it.
use std::collections::BTreeSet;

/// The changed files a reason names; the count says how many there are.
const NAMED: usize = 10;

/// The newest run of a target the CI database holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LastRun {
    pub hash: String,
    pub sha: String,
    pub passed: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reason {
    pub why: String,
    pub changed: Vec<String>,
    pub changed_count: usize,
}

impl Reason {
    pub fn plain(why: impl Into<String>) -> Self {
        Reason { why: why.into(), ..Reason::default() }
    }
}

/// `files` are what the target reads; `changed` what differs between the last run's commit and this one, `None` when that commit is not known here.
pub fn of<'a>(hash: &str, files: impl Iterator<Item = &'a str>, last: Option<&LastRun>, changed: Option<&BTreeSet<String>>) -> Reason {
    let Some(last) = last else { return Reason::plain("no earlier run is known") };
    if last.hash == hash {
        return Reason::plain(if last.passed { "it passed before, but the cache no longer has that pass" } else { "it failed the last time" });
    }
    let commit: String = last.sha.chars().take(9).collect();
    let Some(changed) = changed else { return Reason::plain(format!("something it reads changed since {commit}, a commit this checkout does not have")) };
    let read: BTreeSet<&str> = files.filter(|file| changed.contains(*file)).collect();
    if read.is_empty() {
        return Reason::plain(format!("its definition, a package or a tool version changed since {commit}"));
    }
    let noun = if read.len() == 1 { "file" } else { "files" };
    Reason { why: format!("{} {noun} it reads changed since {commit}", read.len()), changed: read.iter().take(NAMED).map(|file| file.to_string()).collect(), changed_count: read.len() }
}

#[cfg(test)]
mod tests {
    use super::*;

    const READS: [&str; 2] = ["a.rs", "b.rs"];

    fn why(last: Option<(&str, bool)>, changed: Option<&[&str]>) -> Reason {
        let last = last.map(|(hash, passed)| LastRun { hash: hash.into(), sha: "0123456789abcdef".into(), passed });
        let changed = changed.map(|files| files.iter().map(|file| file.to_string()).collect());
        of("now", READS.into_iter(), last.as_ref(), changed.as_ref())
    }

    #[test]
    fn given_the_last_run_of_a_target_when_it_has_to_run_again_then_the_reason_says_what_is_different() {
        // Given a target that reads two files
        // When it never ran, failed with these inputs, or passed with them, then that is the reason
        assert_eq!(why(None, None), Reason::plain("no earlier run is known"));
        assert_eq!(why(Some(("now", false)), None), Reason::plain("it failed the last time"));
        assert_eq!(why(Some(("now", true)), None), Reason::plain("it passed before, but the cache no longer has that pass"));
        // And when its inputs differ, the reason names the changed files it reads and no other
        assert_eq!(why(Some(("old", true)), Some(&["b.rs", "c.rs"])), Reason { why: "1 file it reads changed since 012345678".into(), changed: vec!["b.rs".into()], changed_count: 1 });
        assert_eq!(why(Some(("old", true)), Some(&["c.rs"])), Reason::plain("its definition, a package or a tool version changed since 012345678"));
        assert_eq!(why(Some(("old", true)), None), Reason::plain("something it reads changed since 012345678, a commit this checkout does not have"));
    }

    #[test]
    fn given_more_changed_files_than_a_reason_names_when_explained_then_the_count_is_whole() {
        // Given a target all of whose files changed
        let files: Vec<String> = (0..NAMED + 5).map(|i| format!("{i:02}.rs")).collect();
        let last = LastRun { hash: "old".into(), sha: "abc".into(), passed: true };
        // When it is explained, then the first are named and all are counted
        let reason = of("now", files.iter().map(String::as_str), Some(&last), Some(&files.iter().cloned().collect()));
        assert_eq!((reason.changed.len(), reason.changed_count), (NAMED, NAMED + 5));
        assert_eq!(reason.why, "15 files it reads changed since abc");
    }
}
