//! The repository of a project's directory, read and changed through the agent API's `git` group (the executor's own `git`, with its own
//! credentials): the status and its stream, the refs, switching and creating one, and pulling. The executor says which files changed; the
//! insertions and deletions the app shows are counted here from the diff it gives, and nothing here runs git.
use crate::application::core::Core;
use crate::application::failure::{QueryFailure, field};
use crate::application::ports::{AgentError, Follow, Op};
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use use_case::blocking::{Handler, Message};

/// The most refs one `git.refs` is asked for, and the page size when the app names none.
const REFS_ASK: u32 = 2000;

const REFS_PAGE: usize = 100;

const REFS_PAGE_MAX: usize = 200;

const DEFAULT_REFS: [&str; 2] = ["main", "master"];

pub(crate) fn command_error(operation: &str, cwd: &str, detail: &str) -> Value {
    let mut error = json!({"_tag": "GitCommandError", "operation": operation, "command": "git", "cwd": cwd, "detail": detail});
    let reason = if detail.contains("not a git repository") {
        Some("not_a_repository")
    } else if detail.contains("non-fast-forward") || detail.contains("fetch first") {
        Some("push_rejected_non_fast_forward")
    } else if detail.contains("rejected") {
        Some("push_rejected_by_remote")
    } else if detail.contains("Authentication failed") || detail.contains("could not read Username") {
        Some("authentication_failed")
    } else if detail.contains("already exists") {
        Some("branch_already_exists")
    } else {
        None
    };
    if let (Some(reason), Some(map)) = (reason, error.as_object_mut()) {
        map.insert("reason".into(), json!(reason));
    }
    error
}

/// A directory the pinned server finds no repository in: it resolves a relative one against a directory of its own that holds none.
pub(crate) fn outside_repository(cwd: &str) -> bool {
    !cwd.starts_with('/')
}

fn no_driver(cwd: &str) -> Value {
    json!({"name": "VcsUnsupportedOperationError", "message": format!("VCS operation is unsupported for unknown in VcsDriverRegistry.resolve: No supported VCS repository was detected at {cwd}.")})
}

/// A git command refused before it ran, because no driver serves the directory.
fn command_unrouted(operation: &str, cwd: &str) -> QueryFailure {
    QueryFailure::Error(json!({"_tag": "GitCommandError", "operation": format!("GitWorkflowService.{operation}"), "command": "vcs-route", "cwd": cwd, "detail": "Failed to resolve the VCS driver for this Git command.", "cause": no_driver(cwd)}))
}

pub(crate) fn manager_unrouted(operation: &str, cwd: &str) -> QueryFailure {
    QueryFailure::Error(json!({"_tag": "GitManagerError", "operation": format!("GitWorkflowService.{operation}"), "cwd": cwd, "detail": "Failed to resolve the VCS driver for this Git workflow.", "cause": no_driver(cwd)}))
}

fn manager_error(operation: &str, cwd: &str, detail: &str) -> Value {
    json!({"_tag": "GitManagerError", "operation": operation, "cwd": cwd, "detail": detail})
}

pub(crate) fn text_of<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    value.get(key).and_then(Value::as_str).filter(|s| !s.is_empty())
}

/// Insertions and deletions of each path a unified diff changes, counted from its hunks.
pub(crate) fn numstat(diff: &str) -> Vec<(String, u64, u64)> {
    let mut rows: Vec<(String, u64, u64)> = Vec::new();
    let mut in_hunk = false;
    for line in diff.lines() {
        if let Some(rest) = line.strip_prefix("diff --git ") {
            let path = rest.rsplit_once(" b/").map_or(rest, |(_, new)| new).to_string();
            rows.push((path, 0, 0));
            in_hunk = false;
        } else if line.starts_with("@@") {
            in_hunk = true;
        } else if in_hunk {
            if let Some(last) = rows.last_mut() {
                if line.starts_with('+') {
                    last.1 += 1;
                } else if line.starts_with('-') {
                    last.2 += 1;
                }
            }
        }
    }
    rows
}

/// The two halves of `VcsStatusResult` the executor's status makes: the local state and the remote one.
fn halves(root: &str, status: &Value, has_remote: bool, counts: &HashMap<String, (u64, u64)>) -> (Value, Value) {
    let branch = text_of(status, "branch");
    let files: Vec<Value> = status["files"].as_array().into_iter().flatten().filter_map(|f| f["path"].as_str()).map(|path| {
        let (insertions, deletions) = counts.get(path).copied().unwrap_or((0, 0));
        json!({"path": path, "insertions": insertions, "deletions": deletions})
    }).collect();
    let (insertions, deletions) = files.iter().fold((0, 0), |(i, d), f| (i + f["insertions"].as_u64().unwrap_or(0), d + f["deletions"].as_u64().unwrap_or(0)));
    let mut working_tree = Map::new();
    if root.starts_with('/') {
        working_tree.insert("rootPath".into(), json!(root));
    }
    working_tree.extend([("files".to_string(), json!(files)), ("insertions".into(), json!(insertions)), ("deletions".into(), json!(deletions))]);
    let local = json!({
        "isRepo": true,
        "hasPrimaryRemote": has_remote,
        "isDefaultRef": branch.is_some_and(|b| DEFAULT_REFS.contains(&b)),
        "refName": branch,
        "hasWorkingTreeChanges": !files.is_empty(),
        "workingTree": Value::Object(working_tree),
    });
    let remote = json!({"hasUpstream": text_of(status, "upstream").is_some(), "aheadCount": status["ahead"].as_u64().unwrap_or(0), "behindCount": status["behind"].as_u64().unwrap_or(0), "pr": null});
    (local, remote)
}

pub(crate) fn not_a_repo(e: &AgentError) -> bool {
    e.message().contains("not a git repository")
}

/// What the status stream last told the app, so a frame is sent only for a half that changed.
pub struct StatusFold {
    root: String,
    has_remote: bool,
    local: Value,
    remote: Value,
    /// A branch subscription: the frames are `{refName}` and only the branch moves them.
    branch_only: bool,
}

/// `vcs.refreshStatus`: the status of the repository.
pub struct RefreshStatus<'a>(pub &'a Value);

impl Message for RefreshStatus<'_> {
    type Output = Value;
    type Error = QueryFailure;
}

impl Handler<RefreshStatus<'_>> for Core {
    fn handle(&mut self, RefreshStatus(payload): RefreshStatus<'_>) -> Result<Value, QueryFailure> {
        let root = field(payload, "cwd")?;
        let (mut local, remote, _) = self.git_halves(root).map_err(|e| QueryFailure::Error(manager_error("refreshStatus", root, &e.message())))?;
        if let (Some(into), Some(from)) = (local.as_object_mut(), remote.as_object()) {
            into.extend(from.clone());
        }
        Ok(local)
    }
}

/// `subscribeVcsStatus`: the status as a snapshot, and then what the executor's status stream says changed.
pub struct FollowStatus<'a>(pub &'a Value);

impl Message for FollowStatus<'_> {
    type Output = (StatusFold, Value);
    type Error = QueryFailure;
}

impl Handler<FollowStatus<'_>> for Core {
    fn handle(&mut self, FollowStatus(payload): FollowStatus<'_>) -> Result<(StatusFold, Value), QueryFailure> {
        let root = field(payload, "cwd")?;
        let (local, remote, has_remote) = self.git_halves(root).map_err(|e| QueryFailure::Error(manager_error("subscribeStatus", root, &e.message())))?;
        let first = json!({"_tag": "snapshot", "local": local, "remote": remote});
        Ok((StatusFold { root: root.into(), has_remote, local, remote, branch_only: false }, first))
    }
}

/// `vcs.init`: a repository made by the executor in the folder `cwd` (an absolute folder below its root); a repository that is there stays as it is.
pub struct InitRepository<'a>(pub &'a Value);

impl Message for InitRepository<'_> {
    type Output = ();
    type Error = QueryFailure;
}

impl Handler<InitRepository<'_>> for Core {
    fn handle(&mut self, InitRepository(payload): InitRepository<'_>) -> Result<(), QueryFailure> {
        let cwd = field(payload, "cwd")?;
        if outside_repository(cwd) || payload.get("kind").and_then(Value::as_str).is_some_and(|k| k == "jj") {
            return Err(QueryFailure::Error(t3_contracts::wire::unsupported_error("vcs.init")));
        }
        let failed = |detail: String| QueryFailure::Error(manager_error("init", cwd, &detail));
        let root = self.root().map_err(failed)?;
        let path = crate::application::workspace::projects::relative(&root, cwd).ok_or_else(|| failed(format!("{cwd} is outside the folder this server serves ({root}).")))?;
        let path = if path.is_empty() { ".".to_string() } else { path };
        self.agent().run(&Op::GitInit { path, initial_branch: None, files: Vec::new(), message: None }).map(drop).map_err(|e| failed(e.message()))
    }
}

/// `vcs.refreshBranch`: reads the repository once so its branch is current; the answer carries nothing.
pub struct RefreshBranch<'a>(pub &'a Value);

impl Message for RefreshBranch<'_> {
    type Output = ();
    type Error = QueryFailure;
}

impl Handler<RefreshBranch<'_>> for Core {
    fn handle(&mut self, RefreshBranch(payload): RefreshBranch<'_>) -> Result<(), QueryFailure> {
        let root = field(payload, "cwd")?;
        self.git_halves(root).map(|_| ()).map_err(|e| QueryFailure::Error(manager_error("refreshBranch", root, &e.message())))
    }
}

/// `subscribeVcsBranch`: the branch name, and then a frame each time it changes.
pub struct FollowBranch<'a>(pub &'a Value);

impl Message for FollowBranch<'_> {
    type Output = (StatusFold, Value);
    type Error = QueryFailure;
}

impl Handler<FollowBranch<'_>> for Core {
    fn handle(&mut self, FollowBranch(payload): FollowBranch<'_>) -> Result<(StatusFold, Value), QueryFailure> {
        let root = field(payload, "cwd")?;
        let (local, remote, has_remote) = self.git_halves(root).map_err(|e| QueryFailure::Error(manager_error("subscribeBranch", root, &e.message())))?;
        let first = json!({"refName": local["refName"]});
        Ok((StatusFold { root: root.into(), has_remote, local, remote, branch_only: true }, first))
    }
}

/// `vcs.listRefs`: the branches (and remote branches) a page at a time.
pub struct ListRefs<'a>(pub &'a Value);

impl Message for ListRefs<'_> {
    type Output = Value;
    type Error = QueryFailure;
}

impl Handler<ListRefs<'_>> for Core {
    fn handle(&mut self, ListRefs(payload): ListRefs<'_>) -> Result<Value, QueryFailure> {
        let root = field(payload, "cwd")?;
        if outside_repository(root) {
            return Ok(json!({"refs": [], "isRepo": false, "hasPrimaryRemote": false, "nextCursor": null, "totalCount": 0}));
        }
        let fail = |e: AgentError| QueryFailure::Error(command_error("listRefs", root, &e.message()));
        let kind = match text_of(payload, "refKind") {
            Some("local") => Some("branch"),
            Some("remote") => Some("remote"),
            _ => None,
        };
        let listed = match self.agent().run(&Op::GitRefs { root: root.into(), kind, limit: REFS_ASK }) {
            Ok(listed) => listed,
            Err(e) if not_a_repo(&e) => return Ok(json!({"refs": [], "isRepo": false, "hasPrimaryRemote": false, "nextCursor": null, "totalCount": 0})),
            Err(e) => return Err(fail(e)),
        };
        let query = text_of(payload, "query").map(str::to_lowercase);
        let rows: Vec<Value> = listed["refs"].as_array().into_iter().flatten().filter(|r| r["kind"] != "tag").filter(|r| query.as_ref().is_none_or(|q| r["name"].as_str().is_some_and(|n| n.to_lowercase().contains(q)))).cloned().collect();
        let (cursor, limit) = (payload.get("cursor").and_then(Value::as_u64).unwrap_or(0) as usize, payload.get("limit").and_then(Value::as_u64).map_or(REFS_PAGE, |l| l as usize).min(REFS_PAGE_MAX));
        let has_remote = self.agent().run(&Op::GitUpstream { root: root.into() }).map(|u| u["remotes"].as_array().is_some_and(|r| !r.is_empty())).unwrap_or(false);
        let page: Vec<Value> = rows.iter().skip(cursor).take(limit).map(|r| {
            let name = r["name"].as_str().unwrap_or_default();
            let remote = r["kind"] == "remote";
            let mut shown = json!({"name": name, "current": r["current"].as_bool().unwrap_or(false), "isDefault": DEFAULT_REFS.contains(&name), "worktreePath": null});
            if let Some(map) = shown.as_object_mut() {
                if remote {
                    map.insert("isRemote".into(), json!(true));
                    if let Some((remote_name, _)) = name.split_once('/') {
                        map.insert("remoteName".into(), json!(remote_name));
                    }
                }
                if let Some(upstream) = text_of(r, "upstream") {
                    map.insert("upstreamRef".into(), json!(format!("refs/remotes/{upstream}")));
                }
            }
            shown
        }).collect();
        let next = cursor + page.len();
        Ok(json!({"refs": page, "isRepo": true, "hasPrimaryRemote": has_remote, "nextCursor": if next < rows.len() { json!(next) } else { Value::Null }, "totalCount": rows.len()}))
    }
}

/// `vcs.switchRef`: a branch checked out, or for a remote branch a local one made to track it.
pub struct SwitchRef<'a>(pub &'a Value);

impl Message for SwitchRef<'_> {
    type Output = Value;
    type Error = QueryFailure;
}

impl Handler<SwitchRef<'_>> for Core {
    fn handle(&mut self, SwitchRef(payload): SwitchRef<'_>) -> Result<Value, QueryFailure> {
        let (root, name) = (field(payload, "cwd")?, field(payload, "refName")?);
        if outside_repository(root) {
            return Err(command_unrouted("switchRef", root));
        }
        let fail = |e: AgentError| QueryFailure::Error(command_error("switchRef", root, &e.message()));
        let remote = self.agent().run(&Op::GitRefs { root: root.into(), kind: Some("remote"), limit: REFS_ASK }).map(|r| r["refs"].as_array().is_some_and(|refs| refs.iter().any(|x| x["name"] == name))).unwrap_or(false);
        let local = self.agent().run(&Op::GitRefs { root: root.into(), kind: Some("branch"), limit: REFS_ASK }).map(|r| r["refs"].as_array().is_some_and(|refs| refs.iter().any(|x| x["name"] == name))).unwrap_or(false);
        let moved = self.agent().run(&Op::GitCheckout { root: root.into(), target: name.into(), track: remote && !local }).map_err(fail)?;
        Ok(json!({"refName": text_of(&moved, "branch")}))
    }
}

/// `vcs.createRef`: a branch created at the head, switched to when asked.
pub struct CreateRef<'a>(pub &'a Value);

impl Message for CreateRef<'_> {
    type Output = Value;
    type Error = QueryFailure;
}

impl Handler<CreateRef<'_>> for Core {
    fn handle(&mut self, CreateRef(payload): CreateRef<'_>) -> Result<Value, QueryFailure> {
        let (root, name) = (field(payload, "cwd")?, field(payload, "refName")?);
        if outside_repository(root) {
            return Err(command_unrouted("createRef", root));
        }
        let checkout = payload.get("switchRef").and_then(Value::as_bool).unwrap_or(false);
        self.agent().run(&Op::GitCreateRef { root: root.into(), name: name.into(), from: None, checkout }).map_err(|e| QueryFailure::Error(command_error("createRef", root, &e.message())))?;
        Ok(json!({"refName": name}))
    }
}

/// `vcs.pull`: the current branch fast-forwarded from its upstream; a pull that would not fast-forward is the refusal.
pub struct PullBranch<'a>(pub &'a Value);

impl Message for PullBranch<'_> {
    type Output = Value;
    type Error = QueryFailure;
}

impl Handler<PullBranch<'_>> for Core {
    fn handle(&mut self, PullBranch(payload): PullBranch<'_>) -> Result<Value, QueryFailure> {
        let root = field(payload, "cwd")?;
        if outside_repository(root) {
            return Err(command_unrouted("pullCurrentBranch", root));
        }
        let fail = |detail: &str| QueryFailure::Error(command_error("pull", root, detail));
        let before = self.agent().run(&Op::GitUpstream { root: root.into() }).map_err(|e| fail(&e.message()))?;
        let Some(branch) = text_of(&before, "branch") else { return Err(fail("not on a branch (detached HEAD)")) };
        let pulled = self.agent().run(&Op::GitPull { root: root.into() }).map_err(|e| fail(&e.message()))?;
        if pulled["ok"] == false {
            return Err(fail(&format!("the pull stopped on conflicts: {}", pulled["conflicts"].as_array().into_iter().flatten().filter_map(Value::as_str).collect::<Vec<_>>().join(", "))));
        }
        let status = if pulled["updated"] == true { "pulled" } else { "skipped_up_to_date" };
        Ok(json!({"status": status, "refName": branch, "upstreamRef": text_of(&before, "upstream")}))
    }
}

impl Core {
    fn git_counts(&self, root: &str) -> HashMap<String, (u64, u64)> {
        let diff = self.agent().run(&Op::GitDiff { root: root.into(), base: Some("HEAD".into()), head: None, path: None });
        diff.ok().map(|d| numstat(d["diff"].as_str().unwrap_or_default()).into_iter().map(|(p, i, d)| (p, (i, d))).collect()).unwrap_or_default()
    }

    /// The status, the upstream and the change counts of the repository at `root`, as the two halves of `VcsStatusResult`. A directory that is no
    /// repository is a status that says so.
    fn git_halves(&self, root: &str) -> Result<(Value, Value, bool), AgentError> {
        let no_repository = || {
            let local = json!({"isRepo": false, "hasPrimaryRemote": false, "isDefaultRef": false, "refName": null, "hasWorkingTreeChanges": false, "workingTree": {"files": [], "insertions": 0, "deletions": 0}});
            Ok((local, json!({"hasUpstream": false, "aheadCount": 0, "behindCount": 0, "pr": null}), false))
        };
        if outside_repository(root) {
            return no_repository();
        }
        let status = match self.agent().run(&Op::GitStatus { root: root.into() }) {
            Ok(status) => status,
            Err(e) if not_a_repo(&e) => return no_repository(),
            Err(e) => return Err(e),
        };
        let has_remote = self.agent().run(&Op::GitUpstream { root: root.into() }).map(|u| u["remotes"].as_array().is_some_and(|r| !r.is_empty())).unwrap_or(false);
        let (local, remote) = halves(root, &status, has_remote, &self.git_counts(root));
        Ok((local, remote, has_remote))
    }

    /// Follows the status on a thread of its own, sending a frame for each half that changed until the app's stream is gone or `stop` is set.
    pub(crate) fn follow_vcs_status(&self, mut fold: StatusFold, id: Value, to: Sender<(Value, Value)>, stop: Arc<AtomicBool>) {
        if outside_repository(&fold.root) {
            return;
        }
        let svc = self.clone();
        std::thread::spawn(move || {
            let root = fold.root.clone();
            let result = svc.agent().git_follow(&root, &mut |status| {
                if stop.load(Ordering::SeqCst) {
                    return Follow::Stop;
                }
                let Some(status) = status else { return Follow::Continue };
                let (local, remote) = halves(&root, &status, fold.has_remote, &svc.git_counts(&root));
                let mut frames = Vec::new();
                if fold.branch_only {
                    if local["refName"] != fold.local["refName"] {
                        frames.push(json!({"refName": local["refName"]}));
                    }
                    fold.local = local;
                } else {
                    if local != fold.local {
                        frames.push(json!({"_tag": "localUpdated", "local": local}));
                        fold.local = local;
                    }
                    if remote != fold.remote {
                        frames.push(json!({"_tag": "remoteUpdated", "remote": remote}));
                        fold.remote = remote;
                    }
                }
                if frames.into_iter().any(|frame| to.send((id.clone(), frame)).is_err()) {
                    return Follow::Stop;
                }
                Follow::Continue
            });
            if let Err(e) = result {
                svc.log("vcs.status.stopped", &[("message", e.message())]);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_a_unified_diff_of_two_files_when_counted_then_each_path_has_its_own_insertions_and_deletions_and_header_lines_are_not_counted() {
        // Given a diff that changes one file by two lines and removes a line of another whose text starts with dashes
        let diff = "diff --git a/a.txt b/a.txt\nindex 1..2 100644\n--- a/a.txt\n+++ b/a.txt\n@@ -1 +1,2 @@\n one\n+two\n+three\ndiff --git a/dir/b b.md b/dir/b b.md\n--- a/dir/b b.md\n+++ b/dir/b b.md\n@@ -1,2 +1 @@\n--- not a header\n keep\n";
        // When counted, Then a.txt has two insertions and the other one deletion, and its name keeps the space
        assert_eq!(numstat(diff), [("a.txt".to_string(), 2, 0), ("dir/b b.md".to_string(), 0, 1)]);
    }

    #[test]
    fn given_git_failures_when_turned_into_errors_then_the_reason_the_app_tells_apart_is_named_and_other_text_is_only_detail() {
        assert_eq!(command_error("pull", "/r", "fatal: not a git repository")["reason"], json!("not_a_repository"));
        assert_eq!(command_error("push", "/r", "! [rejected] main -> main (fetch first)")["reason"], json!("push_rejected_non_fast_forward"));
        assert!(command_error("push", "/r", "disk full").get("reason").is_none());
    }
}
