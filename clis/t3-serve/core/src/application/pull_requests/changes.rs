//! What a person does to a pull request.
use crate::application::core::Core;
use crate::application::failure::{QueryFailure, field};
use crate::application::ports::Op;
use crate::application::pull_requests::hosted::{VIEWED_SCOPE, failure, refuse, text};
use crate::domain::command::Command;
use serde_json::{Value, json};
use std::convert::Infallible;
use use_case::blocking::{Handler, Message};

pub(crate) const PULL_REQUEST_COMMANDS: [&str; 3] = ["thread.pull-request.link", "thread.pull-request.unlink", "thread.pull-request.watch"];

fn reaction_content(content: &str) -> Option<&'static str> {
    Some(match content {
        "thumbs-up" => "+1",
        "thumbs-down" => "-1",
        "laugh" => "laugh",
        "hooray" => "hooray",
        "confused" => "confused",
        "heart" => "heart",
        "rocket" => "rocket",
        "eyes" => "eyes",
        _ => return None,
    })
}

pub struct CommentOnPullRequest<'a>(pub &'a Value);

impl Message for CommentOnPullRequest<'_> {
    type Output = ();
    type Error = QueryFailure;
}

impl Handler<CommentOnPullRequest<'_>> for Core {
    fn handle(&mut self, CommentOnPullRequest(payload): CommentOnPullRequest<'_>) -> Result<(), QueryFailure> {
        self.act("comment", payload, "pr.comment", json!({"body": field(payload, "body")?}))
    }
}

pub struct ReplyToReviewThread<'a>(pub &'a Value);

impl Message for ReplyToReviewThread<'_> {
    type Output = ();
    type Error = QueryFailure;
}

impl Handler<ReplyToReviewThread<'_>> for Core {
    fn handle(&mut self, ReplyToReviewThread(payload): ReplyToReviewThread<'_>) -> Result<(), QueryFailure> {
        self.act("replyToThread", payload, "pr.reply", json!({"thread": field(payload, "threadId")?, "body": field(payload, "body")?}))
    }
}

pub struct ResolveReviewThread<'a>(pub &'a Value);

impl Message for ResolveReviewThread<'_> {
    type Output = ();
    type Error = QueryFailure;
}

impl Handler<ResolveReviewThread<'_>> for Core {
    fn handle(&mut self, ResolveReviewThread(payload): ResolveReviewThread<'_>) -> Result<(), QueryFailure> {
        self.act("setThreadResolution", payload, "pr.resolveThread", json!({"thread": field(payload, "threadId")?, "resolved": payload["resolved"].as_bool().unwrap_or(true)}))
    }
}

pub struct ReactToComment<'a>(pub &'a Value);

impl Message for ReactToComment<'_> {
    type Output = ();
    type Error = QueryFailure;
}

impl Handler<ReactToComment<'_>> for Core {
    fn handle(&mut self, ReactToComment(payload): ReactToComment<'_>) -> Result<(), QueryFailure> {
        let content = reaction_content(field(payload, "content")?).ok_or_else(|| QueryFailure::Defect("Expected a reaction content\n  at [\"content\"]".into()))?;
        let subject = match text(payload, "subjectId") {
            Some(id) => json!({"target": "comment", "comment_id": id.parse::<u64>().map_err(|_| refuse("setReaction", "a reaction names a comment by its numeric id"))?}),
            None => json!({"target": "pr"}),
        };
        let mut extra = subject;
        extra["content"] = json!(content);
        extra["undo"] = if payload["reacted"] == json!(false) { json!(true) } else { Value::Null };
        self.act("setReaction", payload, "pr.react", extra)
    }
}

/// `pullRequests.updateComment`: a conversation comment or a review comment given new text; the comment's id and the text go to the executor,
/// which sends the text to the host on stdin.
pub struct EditComment<'a>(pub &'a Value);

impl Message for EditComment<'_> {
    type Output = ();
    type Error = QueryFailure;
}

impl Handler<EditComment<'_>> for Core {
    fn handle(&mut self, EditComment(payload): EditComment<'_>) -> Result<(), QueryFailure> {
        let kind = match field(payload, "kind")? {
            "review-comment" => "review",
            _ => "issue",
        };
        self.act("updateComment", payload, "pr.editComment", json!({"comment": field(payload, "commentId")?, "kind": kind, "body": field(payload, "body")?}))
    }
}

pub struct RequestReviewers<'a>(pub &'a Value);

impl Message for RequestReviewers<'_> {
    type Output = ();
    type Error = QueryFailure;
}

impl Handler<RequestReviewers<'_>> for Core {
    fn handle(&mut self, RequestReviewers(payload): RequestReviewers<'_>) -> Result<(), QueryFailure> {
        let ids: Vec<&str> = payload["reviewers"].as_array().into_iter().flatten().filter_map(|r| r["id"].as_str()).collect();
        let key = if payload["requested"].as_bool().unwrap_or(true) { "add" } else { "remove" };
        self.act("requestReviewers", payload, "pr.requestReviewers", json!({ key: ids }))
    }
}

pub struct SetLabels<'a>(pub &'a Value);

impl Message for SetLabels<'_> {
    type Output = ();
    type Error = QueryFailure;
}

impl Handler<SetLabels<'_>> for Core {
    fn handle(&mut self, SetLabels(payload): SetLabels<'_>) -> Result<(), QueryFailure> {
        let names: Vec<&str> = payload["labels"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        let key = if payload["applied"].as_bool().unwrap_or(true) { "add" } else { "remove" };
        self.act("setLabels", payload, "pr.setLabels", json!({ key: names }))
    }
}

pub struct SubmitReview<'a>(pub &'a Value);

impl Message for SubmitReview<'_> {
    type Output = ();
    type Error = QueryFailure;
}

impl Handler<SubmitReview<'_>> for Core {
    fn handle(&mut self, SubmitReview(payload): SubmitReview<'_>) -> Result<(), QueryFailure> {
        if payload["comments"].as_array().is_some_and(|c| !c.is_empty()) {
            return Err(refuse("submitReview", "inline review comments are not supported by the host's CLI; send the review without them"));
        }
        let verdict = match field(payload, "verdict")? {
            "approve" => "approve",
            "request-changes" => "request_changes",
            _ => "comment",
        };
        self.act("submitReview", payload, "pr.review", json!({"verdict": verdict, "body": payload["body"].as_str().filter(|b| !b.is_empty())}))
    }
}

pub struct EditPullRequest<'a>(pub &'a Value);

impl Message for EditPullRequest<'_> {
    type Output = ();
    type Error = QueryFailure;
}

impl Handler<EditPullRequest<'_>> for Core {
    fn handle(&mut self, EditPullRequest(payload): EditPullRequest<'_>) -> Result<(), QueryFailure> {
        let (title, body) = (text(payload, "title"), payload.get("body").and_then(Value::as_str));
        if title.is_none() && body.is_none() {
            return Err(refuse("update", "only the title and the description can be changed through the host's CLI"));
        }
        self.act("update", payload, "pr.edit", json!({"title": title, "body": body}))
    }
}

/// `pullRequests.runAction`: merge, ready, draft, update-branch and auto-merge; the rest are not things the CLIs do.
pub struct RunPullRequestAction<'a>(pub &'a Value);

impl Message for RunPullRequestAction<'_> {
    type Output = ();
    type Error = QueryFailure;
}

impl Handler<RunPullRequestAction<'_>> for Core {
    fn handle(&mut self, RunPullRequestAction(payload): RunPullRequestAction<'_>) -> Result<(), QueryFailure> {
        let method = text(payload, "mergeMethod");
        match field(payload, "action")? {
            "merge" => self.act("runAction", payload, "pr.merge", json!({"method": method})),
            "enable-auto-merge" => self.act("runAction", payload, "pr.merge", json!({"method": method, "auto": true})),
            "ready" => self.act("runAction", payload, "pr.ready", json!({})),
            "draft" => self.act("runAction", payload, "pr.ready", json!({"undo": true})),
            "update-branch" => self.act("runAction", payload, "pr.updateBranch", json!({"rebase": text(payload, "updateMethod") == Some("rebase")})),
            other => Err(refuse("runAction", &format!("{other} is not something the host's CLI does"))),
        }
    }
}

/// `pullRequests.reportState`: nothing is kept of a pull request's state (t3 serve keeps no pull request cache), but the project must be one a provider serves.
pub struct ReportPullRequestState<'a>(pub &'a Value);

impl Message for ReportPullRequestState<'_> {
    type Output = ();
    type Error = QueryFailure;
}

impl Handler<ReportPullRequestState<'_>> for Core {
    fn handle(&mut self, ReportPullRequestState(payload): ReportPullRequestState<'_>) -> Result<(), QueryFailure> {
        self.project("reportState", &payload["reference"]).map(drop)
    }
}

/// `pullRequests.invalidate`: nothing is cached, so it only tells the readers (a files-viewed-only one tells none, as the host's does not).
pub struct RefreshPullRequests<'a>(pub &'a Value);

impl Message for RefreshPullRequests<'_> {
    type Output = ();
    type Error = Infallible;
}

impl Handler<RefreshPullRequests<'_>> for Core {
    fn handle(&mut self, RefreshPullRequests(payload): RefreshPullRequests<'_>) -> Result<(), Infallible> {
        if payload["filesViewedOnly"].as_bool() != Some(true) {
            self.2.bump_refresh();
        }
        Ok(())
    }
}

pub struct MarkFilesViewed<'a>(pub &'a Value);

impl Message for MarkFilesViewed<'_> {
    type Output = ();
    type Error = QueryFailure;
}

impl Handler<MarkFilesViewed<'_>> for Core {
    fn handle(&mut self, MarkFilesViewed(payload): MarkFilesViewed<'_>) -> Result<(), QueryFailure> {
        let mut marks = self.viewed_files(payload)?;
        for press in payload["files"].as_array().into_iter().flatten() {
            let Some(path) = press["path"].as_str() else { continue };
            if press["viewed"].as_bool().unwrap_or(false) {
                marks.insert(path.to_string(), json!("viewed"));
            } else {
                marks.remove(path);
            }
        }
        self.agent().run(&Op::StateSet { scope: VIEWED_SCOPE.into(), key: self.viewed_key(payload)?, value: Value::Object(marks) }).map(drop).map_err(|e| failure("setFilesViewed", "github", &e))
    }
}

impl Core {
    /// One action of the hosted group for the pull request `payload` names, answered with no value.
    fn act(&self, operation: &str, payload: &Value, method: &'static str, extra: Value) -> Result<(), QueryFailure> {
        let target = self.target(operation, payload)?;
        let mut params = json!({"number": Self::number(payload)?});
        if let (Some(into), Some(from)) = (params.as_object_mut(), extra.as_object()) {
            into.extend(from.clone());
        }
        self.ask_hosted(operation, &target, method, params).map(drop)
    }

    fn thread_links(&self, thread: &str) -> Result<Vec<Value>, String> {
        let stored = self.agent().run(&Op::StateGet { scope: VIEWED_SCOPE.into(), key: format!("thread.pullRequests:{thread}") }).map_err(|e| e.message())?;
        Ok(stored["value"].as_array().cloned().unwrap_or_default())
    }

    fn set_state(&self, key: String, value: Value) -> Result<(), String> {
        self.agent().run(&Op::StateSet { scope: VIEWED_SCOPE.into(), key, value }).map(drop).map_err(|e| e.message())
    }

    /// `thread.pull-request.link`, `.unlink` and `.watch`: the links of a thread kept in the agent API's `state` (per thread, and per pull
    /// request the threads that link it), so they outlive this server's rows and `pullRequests.linkedThreads` can read them back.
    pub(crate) fn pull_request_command(&self, cmd: &Command) -> Result<(), String> {
        let thread = cmd.require("threadId")?;
        let (host, repository) = (cmd.require("host")?, cmd.require("repository")?);
        let number = cmd.body.get("number").and_then(Value::as_u64).filter(|n| *n > 0).ok_or_else(|| format!("{} needs number", cmd.kind))?;
        let same = |e: &Value| e["host"] == host && e["repository"] == repository && e["number"] == number;
        let mut links = self.thread_links(thread)?;
        let entry = |source: &Value, url: &Value, watching: bool| json!({"host": host, "repository": repository, "number": number, "url": url, "source": source, "watching": watching});
        match cmd.kind.as_str() {
            "thread.pull-request.link" => {
                let (url, source) = (cmd.require("url")?, cmd.require("source")?);
                let watching = links.iter().find(|e| same(e)).is_some_and(|e| e["watching"] == json!(true));
                links.retain(|e| !same(e));
                links.push(entry(&json!(source), &json!(url), watching));
            }
            "thread.pull-request.unlink" => links.retain(|e| !same(e)),
            _ => {
                let watching = cmd.body.get("watching").and_then(Value::as_bool).ok_or("thread.pull-request.watch needs watching")?;
                match links.iter_mut().find(|e| same(e)) {
                    Some(found) => found["watching"] = json!(watching),
                    None => {
                        let link = cmd.body.get("link").filter(|l| l.is_object()).ok_or("thread.pull-request.watch names a pull request this thread has not linked and gives no link for it")?;
                        links.push(entry(&link["source"], &link["url"], watching));
                    }
                }
            }
        }
        let linked = links.iter().any(same);
        self.set_state(format!("thread.pullRequests:{thread}"), json!(links))?;
        let key = format!("pr.threads:{repository}:{number}");
        let mut threads: Vec<Value> = self.agent().run(&Op::StateGet { scope: VIEWED_SCOPE.into(), key: key.clone() }).map_err(|e| e.message())?["value"].as_array().cloned().unwrap_or_default();
        threads.retain(|t| t != thread);
        if linked {
            threads.push(json!(thread));
        }
        self.set_state(key, json!(threads))
    }

    pub(crate) fn viewed_key(&self, payload: &Value) -> Result<String, QueryFailure> {
        Ok(format!("pr.viewed:{}:{}:{}", field(payload, "projectId")?, text(payload, "repository").unwrap_or_default(), Self::number(payload)?))
    }

    /// The refresh epoch the stream of `pullRequests.subscribeRefreshes` has reached; 0 until a reader was told.
    pub(crate) fn pr_refresh_epoch(&self) -> u64 {
        self.2.refresh_epoch()
    }
}
