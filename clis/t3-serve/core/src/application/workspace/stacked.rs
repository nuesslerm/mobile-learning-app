//! The stacked actions (stage, commit, push) with their progress.
use crate::application::core::Core;
use crate::application::failure::{QueryFailure, field};
use crate::application::ports::{AgentError, Op};
use crate::application::workspace::vcs::{manager_unrouted, outside_repository, text_of};
use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use use_case::blocking::{Handler, Message};

pub(crate) const COMMIT_LOG: u32 = 1;

struct Stacked {
    svc: Core,
    id: Value,
    to: Sender<(Value, Value)>,
    stop: Arc<AtomicBool>,
    action_id: String,
    root: String,
    action: String,
    message: Option<String>,
    paths: Vec<String>,
    feature_branch: bool,
}

impl Stacked {
    fn frame(&self, kind: &str, extra: Value) -> bool {
        let mut frame = json!({"actionId": self.action_id, "cwd": self.root, "action": self.action, "kind": kind});
        if let (Some(into), Some(from)) = (frame.as_object_mut(), extra.as_object()) {
            into.extend(from.clone());
        }
        !self.stop.load(Ordering::SeqCst) && self.to.send((self.id.clone(), frame)).is_ok()
    }

    fn agent(&self, op: &Op) -> Result<Value, AgentError> {
        self.svc.agent().run(op)
    }

    fn fail(&self, phase: Option<&str>, message: &str) {
        self.frame("action_failed", json!({"phase": phase, "message": if message.trim().is_empty() { "the action failed" } else { message.trim() }}));
    }

    fn go(&self) {
        let wants = |step: &str| match step {
            "commit" => self.action.starts_with("commit"),
            "push" => self.action.contains("push"),
            _ => self.action.ends_with("pr"),
        };
        let mut phases: Vec<&str> = Vec::new();
        if self.feature_branch && wants("commit") {
            phases.push("branch");
        }
        phases.extend(["commit", "push", "pr"].into_iter().filter(|p| wants(p)));
        if !self.frame("action_started", json!({"phases": phases})) {
            return;
        }
        let end = |this: &Self| {
            let _ = this.to.send((this.id.clone(), t3_contracts::rpc::end_marker()));
        };
        let mut result = json!({
            "action": self.action,
            "branch": {"status": "skipped_not_requested"},
            "commit": {"status": "skipped_not_requested"},
            "push": {"status": "skipped_not_requested"},
            "pr": {"status": "skipped_not_requested"},
        });
        if phases.contains(&"branch") {
            self.frame("phase_started", json!({"phase": "branch", "label": "Creating a branch"}));
            let name = branch_name(self.message.as_deref().unwrap_or("changes"));
            if let Err(e) = self.agent(&Op::GitCreateRef { root: self.root.clone(), name: name.clone(), from: None, checkout: true }) {
                self.fail(Some("branch"), &e.message());
                return end(self);
            }
            result["branch"] = json!({"status": "created", "name": name});
        }
        if wants("commit") {
            self.frame("phase_started", json!({"phase": "commit", "label": "Committing"}));
            let Some(message) = self.message.clone() else {
                self.fail(Some("commit"), "a commit message is required: this server does not write one");
                return end(self);
            };
            let paths = if self.paths.is_empty() { vec![".".to_string()] } else { self.paths.clone() };
            if let Err(e) = self.agent(&Op::GitStage { root: self.root.clone(), paths }) {
                self.fail(Some("commit"), &e.message());
                return end(self);
            }
            let clean = self.agent(&Op::GitStatus { root: self.root.clone() }).map(|s| s["files"].as_array().is_none_or(|f| f.iter().all(|x| x["index"] == "." || x["index"] == "?"))).unwrap_or(false);
            if clean {
                result["commit"] = json!({"status": "skipped_no_changes"});
            } else {
                match self.agent(&Op::GitCommit { root: self.root.clone(), message: message.clone() }) {
                    Ok(done) => result["commit"] = json!({"status": "created", "commitSha": done["sha"], "subject": done["subject"]}),
                    Err(e) => {
                        self.fail(Some("commit"), &e.message());
                        return end(self);
                    }
                }
            }
        }
        if wants("push") {
            self.frame("phase_started", json!({"phase": "push", "label": "Pushing"}));
            let before = self.agent(&Op::GitUpstream { root: self.root.clone() }).unwrap_or_default();
            let has_upstream = before["has_upstream"] == true;
            let up_to_date = has_upstream && before["ahead"] == 0;
            if up_to_date {
                result["push"] = json!({"status": "skipped_up_to_date", "branch": before["branch"]});
            } else {
                match self.agent(&Op::GitPush { root: self.root.clone(), set_upstream: !has_upstream }) {
                    Ok(done) => result["push"] = json!({"status": "pushed", "branch": done["branch"], "upstreamBranch": format!("{}/{}", done["remote"].as_str().unwrap_or("origin"), done["branch"].as_str().unwrap_or_default()), "setUpstream": !has_upstream}),
                    Err(e) => {
                        self.fail(Some("push"), &e.message());
                        return end(self);
                    }
                }
            }
        }
        if wants("pr") {
            self.frame("phase_started", json!({"phase": "pr", "label": "Opening a pull request"}));
            self.fail(Some("pr"), "pull requests are not served by this server yet");
            return end(self);
        }
        let toast = json!({"title": toast_title(&result), "cta": {"kind": "none"}});
        result["toast"] = toast;
        self.frame("action_finished", json!({"result": result}));
        end(self);
    }
}

fn toast_title(result: &Value) -> String {
    let (commit, push) = (result["commit"]["status"].as_str().unwrap_or_default(), result["push"]["status"].as_str().unwrap_or_default());
    match (commit, push) {
        ("created", "pushed") => "Committed and pushed",
        ("created", _) => "Committed",
        (_, "pushed") => "Pushed",
        _ => "Nothing to do",
    }
    .to_string()
}

/// A branch name from a commit message: `t3code/` and its words, lowercase, `-` between.
fn branch_name(message: &str) -> String {
    let words: Vec<String> = message.lines().next().unwrap_or_default().split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty()).take(6).map(str::to_lowercase).collect();
    format!("t3code/{}", if words.is_empty() { "changes".to_string() } else { words.join("-") })
}

/// `git.runStackedAction`: the steps of the action in order on a thread of its own, each reported as a progress frame, the stream ending
/// with `action_finished` or `action_failed`.
pub struct RunStackedAction<'a> {
    pub payload: &'a Value,
    pub id: Value,
    pub to: Sender<(Value, Value)>,
    pub stop: Arc<AtomicBool>,
}

impl Message for RunStackedAction<'_> {
    type Output = ();
    type Error = QueryFailure;
}

impl Handler<RunStackedAction<'_>> for Core {
    fn handle(&mut self, RunStackedAction { payload, id, to, stop }: RunStackedAction<'_>) -> Result<(), QueryFailure> {
        let (action_id, root, action) = (field(payload, "actionId")?.to_string(), field(payload, "cwd")?.to_string(), field(payload, "action")?.to_string());
        if !["commit", "push", "create_pr", "commit_push", "commit_push_pr"].contains(&action.as_str()) {
            return Err(QueryFailure::Defect("Expected a stacked action\n  at [\"action\"]".into()));
        }
        if outside_repository(&root) {
            return Err(manager_unrouted("runStackedAction", &root));
        }
        let message = text_of(payload, "commitMessage").map(str::to_string);
        let paths: Vec<String> = payload.get("filePaths").and_then(Value::as_array).map(|p| p.iter().filter_map(Value::as_str).map(str::to_string).collect()).unwrap_or_default();
        let feature_branch = payload.get("featureBranch").and_then(Value::as_bool).unwrap_or(false);
        let svc = self.clone();
        std::thread::spawn(move || {
            let run = Stacked { svc, id, to, stop, action_id, root, action, message, paths, feature_branch };
            run.go();
        });
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_commit_messages_when_made_into_branch_names_then_they_are_lowercase_words_under_the_prefix_and_an_empty_one_is_changes() {
        assert_eq!(branch_name("Fix the Login page!\n\nbody"), "t3code/fix-the-login-page");
        assert_eq!(branch_name("***"), "t3code/changes");
    }
}
