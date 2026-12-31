//! The diffs a review shows, capped at what the app can draw.
use crate::application::core::Core;
use crate::application::failure::{QueryFailure, field};
use crate::application::ports::{AgentError, Op};
use crate::application::workspace::stacked::COMMIT_LOG;
use crate::application::workspace::vcs::{command_error, numstat, outside_repository, text_of};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use t3_contracts::time::iso;
use use_case::blocking::{Handler, Message};

/// The most characters of one diff a review source carries.
const DIFF_CAP: usize = 1_000_000;

/// A review read of a directory beyond the workspace root.
pub(crate) fn review_outside(operation: &str, what: &str, cwd: &str) -> QueryFailure {
    QueryFailure::Error(json!({"_tag": "VcsRepositoryDetectionError", "operation": format!("ReviewService.{operation}"), "cwd": cwd, "detail": format!("Review {what} cwd must stay within the configured workspace root.")}))
}

fn hash(text: &str) -> String {
    hex::encode(Sha256::digest(text.as_bytes()))[..16].to_string()
}

fn capped(diff: &str) -> (String, bool) {
    if diff.len() <= DIFF_CAP {
        return (diff.to_string(), false);
    }
    let mut end = DIFF_CAP;
    while !diff.is_char_boundary(end) {
        end -= 1;
    }
    (diff[..end].to_string(), true)
}

/// One source of a diff preview: what it is called and the two revisions (and the path) its diff is asked for.
struct Source<'a> {
    id: &'a str,
    kind: &'a str,
    title: &'a str,
    base: Option<&'a str>,
    head: Option<&'a str>,
    path: Option<&'a str>,
    subject: Option<String>,
}

/// `review.getDiffPreview`: the working tree against the head, the branch against `baseRef`, and one commit, each as a source.
pub struct ReadReviewDiff<'a>(pub &'a Value);

impl Message for ReadReviewDiff<'_> {
    type Output = Value;
    type Error = QueryFailure;
}

impl Handler<ReadReviewDiff<'_>> for Core {
    fn handle(&mut self, ReadReviewDiff(payload): ReadReviewDiff<'_>) -> Result<Value, QueryFailure> {
        let root = field(payload, "cwd")?;
        if outside_repository(root) {
            return Err(review_outside("getDiffPreview", "diff preview", root));
        }
        let fail = |e: AgentError| QueryFailure::Error(command_error("reviewDiffPreview", root, &e.message()));
        let file = payload.get("file").filter(|f| f.is_object());
        let only = file.and_then(|f| text_of(f, "sourceKind"));
        let path = file.and_then(|f| text_of(f, "path"));
        let wants = |kind: &str| only.is_none_or(|o| o == kind);
        let mut sources = Vec::new();
        if wants("working-tree") {
            sources.push(self.diff_source(root, Source { id: "working-tree", kind: "working-tree", title: "Working tree", base: Some("HEAD"), head: None, path, subject: None }).map_err(fail)?);
        }
        if let (Some(base), true) = (text_of(payload, "baseRef"), wants("branch-range")) {
            sources.push(self.diff_source(root, Source { id: "branch-range", kind: "branch-range", title: "Branch changes", base: Some(base), head: Some("HEAD"), path, subject: None }).map_err(fail)?);
        }
        if let (Some(sha), true) = (text_of(payload, "commitSha"), wants("commit")) {
            let subject = self.agent().run(&Op::GitHistory { root: root.into(), rev: Some(sha.into()), limit: COMMIT_LOG }).ok().and_then(|h| h["commits"][0]["subject"].as_str().map(str::to_string));
            let parent = format!("{sha}^");
            let id = format!("commit:{sha}");
            let title = subject.clone().unwrap_or_else(|| sha.to_string());
            sources.push(self.diff_source(root, Source { id: &id, kind: "commit", title: &title, base: Some(&parent), head: Some(sha), path, subject }).map_err(fail)?);
        }
        Ok(json!({"cwd": root, "generatedAt": iso(self.now_ms()), "sources": sources}))
    }
}

/// `review.getDiffFileContents`: a changed file as it was and as it is, from the revisions the source names (the working tree's own file
/// for the new side of the working tree).
pub struct ReadReviewFile<'a>(pub &'a Value);

impl Message for ReadReviewFile<'_> {
    type Output = Value;
    type Error = QueryFailure;
}

impl Handler<ReadReviewFile<'_>> for Core {
    fn handle(&mut self, ReadReviewFile(payload): ReadReviewFile<'_>) -> Result<Value, QueryFailure> {
        let root = field(payload, "cwd")?;
        let (kind, change) = (field(payload, "sourceKind")?, field(payload, "changeType")?);
        let (old_path, new_path) = (field(payload, "oldPath")?, field(payload, "newPath")?);
        if outside_repository(root) {
            return Err(review_outside("getDiffFileContents", "diff file contents", root));
        }
        let (base, head) = (text_of(payload, "baseRef"), text_of(payload, "headRef"));
        let fail = |e: AgentError| QueryFailure::Error(command_error("reviewDiffFileContents", root, &e.message()));
        let blob = |rev: &str, path: &str| -> Result<String, QueryFailure> {
            match self.agent().run(&Op::GitBlob { root: root.into(), rev: rev.into(), path: path.into() }) {
                Ok(blob) => Ok(blob["text"].as_str().unwrap_or_default().to_string()),
                Err(AgentError::Refused { code, .. }) if code == "NOT_FOUND" => Ok(String::new()),
                Err(e) => Err(fail(e)),
            }
        };
        let (old_rev, new_rev) = match kind {
            "branch-range" => (base.unwrap_or("HEAD").to_string(), head.unwrap_or("HEAD").to_string()),
            "commit" => (format!("{}^", head.unwrap_or("HEAD")), head.unwrap_or("HEAD").to_string()),
            _ => ("HEAD".to_string(), String::new()),
        };
        let old = if change == "new" { String::new() } else { blob(&old_rev, old_path)? };
        let new = if change == "deleted" {
            String::new()
        } else if kind == "working-tree" {
            self.agent().read_file(root, new_path).unwrap_or_default()
        } else {
            blob(&new_rev, new_path)?
        };
        Ok(json!({"oldContents": old, "newContents": new}))
    }
}

impl Core {
    fn diff_source(&self, root: &str, src: Source) -> Result<Value, AgentError> {
        let Source { id, kind, title, base, head, path, subject } = src;
        let op = Op::GitDiff { root: root.into(), base: base.map(str::to_string), head: head.map(str::to_string), path: path.map(str::to_string) };
        let raw = self.agent().run(&op)?;
        let (diff, truncated) = capped(raw["diff"].as_str().unwrap_or_default());
        let files: Vec<Value> = numstat(&diff).into_iter().map(|(path, additions, deletions)| json!({"path": path, "previousPath": null, "additions": additions, "deletions": deletions})).collect();
        let mut source = json!({"id": id, "kind": kind, "title": title, "baseRef": if kind == "working-tree" { Value::Null } else { json!(base) }, "headRef": if kind == "working-tree" { Value::Null } else { json!(head) }, "diff": diff, "diffHash": hash(&diff), "truncated": truncated, "files": files});
        if let (Some(subject), Some(map)) = (subject, source.as_object_mut()) {
            map.insert("commitSubject".into(), json!(subject));
        }
        Ok(source)
    }
}
