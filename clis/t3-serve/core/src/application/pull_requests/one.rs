//! What the phone reads of one pull request.
use crate::application::access::gates::EnvironmentRequest;
use crate::application::core::{Core, Refusal};
use crate::application::failure::{QueryFailure, field};
use crate::application::ports::AgentError;
use crate::application::pull_requests::hosted::{OPERATION, Project, Target, UNAVAILABLE, actor, capabilities, check_rows, failure, host_of, labels, provider_of, refuse, text, when};
use serde_json::{Value, json};
use use_case::blocking::{Handler, Message};

/// A line count of the paths a change touches, split by what the files are, judged from their paths.
pub(crate) fn breakdown(files: &[Value]) -> Value {
    let mut parts: Vec<(&str, u64, u64)> = ["code", "tests", "mocks", "generated", "docs"].iter().map(|k| (*k, 0, 0)).collect();
    for file in files {
        let path = file["path"].as_str().unwrap_or_default().to_lowercase();
        let kind = if path.contains("mock") || path.contains("fixture") {
            "mocks"
        } else if path.contains("test") || path.contains("spec") {
            "tests"
        } else if path.ends_with(".lock") || path.contains("lock.json") || path.contains(".generated.") || path.contains("/dist/") || path.contains("generated/") {
            "generated"
        } else if path.ends_with(".md") || path.starts_with("docs/") {
            "docs"
        } else {
            "code"
        };
        if let Some(part) = parts.iter_mut().find(|(k, _, _)| *k == kind) {
            part.1 += file["additions"].as_u64().unwrap_or(0);
            part.2 += file["deletions"].as_u64().unwrap_or(0);
        }
    }
    Value::Object(parts.into_iter().map(|(k, a, d)| (k.to_string(), json!({"additions": a, "deletions": d}))).collect())
}

/// A review thread of the neutral shape as T3's: a thread with no file has no place in a diff, so it has no row.
fn thread_row(t: &Value) -> Option<Value> {
    let comments: Vec<Value> = t["comments"].as_array().into_iter().flatten().map(|c| json!({"id": c["id"], "author": actor(text(c, "author")), "body": c["body"], "createdAt": when(&c["created_at_ms"]), "url": c["url"]})).collect();
    Some(json!({"id": text(t, "id")?, "path": text(t, "path")?, "line": t["line"].as_u64().filter(|l| *l > 0), "side": "right", "isResolved": t["resolved"].as_bool().unwrap_or(false), "isOutdated": t["outdated"].as_bool().unwrap_or(false), "comments": comments, "commentCount": comments.len()}))
}

/// `pullRequests.summary`
pub struct ReadSummary<'a>(pub &'a Value);

impl Message for ReadSummary<'_> {
    type Output = Value;
    type Error = QueryFailure;
}

impl Handler<ReadSummary<'_>> for Core {
    fn handle(&mut self, ReadSummary(payload): ReadSummary<'_>) -> Result<Value, QueryFailure> {
        let target = self.target("summary", payload)?;
        let number = Self::number(payload)?;
        let pr = self.view("summary", &target, number)?;
        self.summary_of(&target, &pr, number)
    }
}

/// `pullRequests.preview`
pub struct ReadPullRequestPreview<'a>(pub &'a Value);

impl Message for ReadPullRequestPreview<'_> {
    type Output = Value;
    type Error = QueryFailure;
}

impl Handler<ReadPullRequestPreview<'_>> for Core {
    fn handle(&mut self, ReadPullRequestPreview(payload): ReadPullRequestPreview<'_>) -> Result<Value, QueryFailure> {
        let target = self.target("preview", payload)?;
        let number = Self::number(payload)?;
        let pr = self.view("preview", &target, number)?;
        Ok(json!({"projectId": target.project.id, "repository": target.repo.clone().unwrap_or_default(), "number": number, "title": text(&pr, "title").unwrap_or("(untitled)"), "url": text(&pr, "url").ok_or_else(|| refuse("preview", "the host gave a pull request without a url"))?, "author": actor(text(&pr, "author")), "state": text(&pr, "state").unwrap_or("open"), "isDraft": pr["draft"].as_bool().unwrap_or(false), "createdAt": when(&pr["created_at_ms"])}))
    }
}

/// `pullRequests.routing`: the account the machine is signed in as for the project's host.
pub struct ReadRouting<'a>(pub &'a Value);

impl Message for ReadRouting<'_> {
    type Output = Value;
    type Error = QueryFailure;
}

impl Handler<ReadRouting<'_>> for Core {
    fn handle(&mut self, ReadRouting(payload): ReadRouting<'_>) -> Result<Value, QueryFailure> {
        let target = self.target("routing", payload)?;
        let identity = self.identity("routing", &target)?;
        Ok(json!({"accountId": identity["accountId"], "host": identity["host"], "provider": identity["provider"], "viewer": identity["viewer"], "projectTitle": target.project.title, "workspaceRoot": target.project.root}))
    }
}

/// `pullRequests.routingIdentity`: the same for a host, with no project.
pub struct ReadRoutingIdentity<'a>(pub &'a Value);

impl Message for ReadRoutingIdentity<'_> {
    type Output = Value;
    type Error = QueryFailure;
}

impl Handler<ReadRoutingIdentity<'_>> for Core {
    fn handle(&mut self, ReadRoutingIdentity(payload): ReadRoutingIdentity<'_>) -> Result<Value, QueryFailure> {
        let host = field(payload, "host")?;
        let target = Target { provider: provider_of(Some(host)), host: Some(host.to_string()), repo: None, project: Project { id: String::new(), title: String::new(), root: String::new() } };
        self.identity("routingIdentity", &target)
    }
}

/// `pullRequests.detail`: the pull request with its checks and what the host lets the viewer do.
pub struct ReadPullRequest<'a>(pub &'a Value);

impl Message for ReadPullRequest<'_> {
    type Output = Value;
    type Error = QueryFailure;
}

impl Handler<ReadPullRequest<'_>> for Core {
    fn handle(&mut self, ReadPullRequest(payload): ReadPullRequest<'_>) -> Result<Value, QueryFailure> {
        let target = self.target("detail", payload)?;
        let number = Self::number(payload)?;
        let pr = self.view("detail", &target, number)?;
        let checks = check_rows(&self.ask_hosted("detail", &target, "pr.checks", json!({"number": number}))?);
        let (capabilities, permissions) = capabilities(target.provider);
        let mut detail = self.summary_of(&target, &pr, number)?;
        let map = detail.as_object_mut().expect("a summary is an object");
        map.retain(|k, _| !["reviewDecision", "mergeability"].contains(&k.as_str()));
        let merge = target.provider == "github";
        map.extend([
            ("capabilities".to_string(), capabilities),
            ("viewerPermissions".into(), permissions),
            ("projectTitle".into(), json!(target.project.title)),
            ("workspaceRoot".into(), json!(target.project.root)),
            ("body".into(), json!(pr["body"].as_str().unwrap_or_default())),
            ("mergeability".into(), json!(text(&pr, "mergeable").unwrap_or("unknown"))),
            ("createdAt".into(), json!(when(&pr["created_at_ms"]))),
            ("reviewers".into(), json!(pr["reviewers"].as_array().into_iter().flatten().filter_map(Value::as_str).map(|l| actor(Some(l))).collect::<Vec<_>>())),
            ("labels".into(), json!(labels(&pr))),
            ("checks".into(), json!(checks)),
            ("mergeCapabilities".into(), json!({"merge": true, "squash": true, "rebase": merge})),
        ]);
        for (key, from) in [("additions", "additions"), ("deletions", "deletions"), ("changedFiles", "changed_files")] {
            map.insert(key.into(), json!(pr[from].as_u64().unwrap_or(0)));
        }
        if let Some(sha) = text(&pr, "head_sha") {
            map.insert("headSha".into(), json!(sha));
        }
        Ok(detail)
    }
}

/// `pullRequests.checks`
pub struct ReadChecks<'a>(pub &'a Value);

impl Message for ReadChecks<'_> {
    type Output = Value;
    type Error = QueryFailure;
}

impl Handler<ReadChecks<'_>> for Core {
    fn handle(&mut self, ReadChecks(payload): ReadChecks<'_>) -> Result<Value, QueryFailure> {
        let target = self.target("checks", payload)?;
        let number = Self::number(payload)?;
        let pr = self.view("checks", &target, number)?;
        let checks = self.ask_hosted("checks", &target, "pr.checks", json!({"number": number}))?;
        Ok(json!({"state": text(&pr, "state").unwrap_or("open"), "checks": check_rows(&checks)}))
    }
}

/// `pullRequests.activity`: the conversation, the reviews and the review threads. The CLIs list no commits, so none are given.
pub struct ReadActivity<'a>(pub &'a Value);

impl Message for ReadActivity<'_> {
    type Output = Value;
    type Error = QueryFailure;
}

impl Handler<ReadActivity<'_>> for Core {
    fn handle(&mut self, ReadActivity(payload): ReadActivity<'_>) -> Result<Value, QueryFailure> {
        let target = self.target("activity", payload)?;
        let number = Self::number(payload)?;
        let ask = |method: &'static str| self.ask_hosted("activity", &target, method, json!({"number": number}));
        let (comments, reviews, threads) = (ask("pr.comments")?, ask("pr.reviews")?, ask("pr.threads")?);
        let mut rows: Vec<Value> = comments["comments"].as_array().into_iter().flatten().map(|c| json!({"id": c["id"], "kind": "issue-comment", "author": actor(text(c, "author")), "body": c["body"], "createdAt": when(&c["created_at_ms"]), "url": c["url"], "path": null, "reviewState": null})).collect();
        rows.extend(reviews["reviews"].as_array().into_iter().flatten().map(|r| json!({"id": r["id"], "kind": "review", "author": actor(text(r, "author")), "body": r["body"], "createdAt": when(&r["submitted_at_ms"]), "url": null, "path": null, "reviewState": r["state"]})));
        let thread_rows: Vec<Value> = threads["threads"].as_array().into_iter().flatten().filter_map(thread_row).collect();
        Ok(json!({"comments": rows, "commentCount": rows.len(), "commentsTruncated": false, "reviewThreads": thread_rows, "commits": []}))
    }
}

/// `pullRequests.threadComments`: the comments of one review thread.
pub struct ReadThreadComments<'a>(pub &'a Value);

impl Message for ReadThreadComments<'_> {
    type Output = Value;
    type Error = QueryFailure;
}

impl Handler<ReadThreadComments<'_>> for Core {
    fn handle(&mut self, ReadThreadComments(payload): ReadThreadComments<'_>) -> Result<Value, QueryFailure> {
        let target = self.target("threadComments", payload)?;
        let (number, thread) = (Self::number(payload)?, field(payload, "threadId")?);
        let threads = self.ask_hosted("threadComments", &target, "pr.threads", json!({"number": number}))?;
        let found = threads["threads"].as_array().into_iter().flatten().find(|t| t["id"] == thread).and_then(thread_row);
        match found {
            Some(row) => Ok(json!({"comments": row["comments"], "nextCursor": null})),
            None => Err(QueryFailure::Error(json!({"_tag": OPERATION, "operation": "threadComments", "detail": format!("thread {thread} was not found"), "reason": "not-found"}))),
        }
    }
}

/// `pullRequests.changeBreakdown`
pub struct ReadChangeBreakdown<'a>(pub &'a Value);

impl Message for ReadChangeBreakdown<'_> {
    type Output = Value;
    type Error = QueryFailure;
}

impl Handler<ReadChangeBreakdown<'_>> for Core {
    fn handle(&mut self, ReadChangeBreakdown(payload): ReadChangeBreakdown<'_>) -> Result<Value, QueryFailure> {
        let target = self.target("changeBreakdown", payload)?;
        let files = self.ask_hosted("changeBreakdown", &target, "pr.files", json!({"number": Self::number(payload)?}))?;
        Ok(breakdown(files["files"].as_array().map_or(&[], Vec::as_slice)))
    }
}

/// `pullRequests.labelCandidates`: the labels the repository defines and which the pull request has.
pub struct ListLabelCandidates<'a>(pub &'a Value);

impl Message for ListLabelCandidates<'_> {
    type Output = Value;
    type Error = QueryFailure;
}

impl Handler<ListLabelCandidates<'_>> for Core {
    fn handle(&mut self, ListLabelCandidates(payload): ListLabelCandidates<'_>) -> Result<Value, QueryFailure> {
        let target = self.target("labelCandidates", payload)?;
        let pr = self.view("labelCandidates", &target, Self::number(payload)?)?;
        let applied: Vec<&str> = pr["labels"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        let defined = self.ask_hosted("labelCandidates", &target, "pr.labelCandidates", json!({}))?;
        let candidates: Vec<Value> = defined["labels"].as_array().into_iter().flatten().filter_map(|l| Some(json!({"name": text(l, "name")?, "color": l["color"], "description": l["description"], "isApplied": applied.contains(&text(l, "name")?)}))).collect();
        Ok(json!({"candidates": candidates, "truncated": false}))
    }
}

/// `pullRequests.reviewerCandidates`
pub struct ListReviewerCandidates<'a>(pub &'a Value);

impl Message for ListReviewerCandidates<'_> {
    type Output = Value;
    type Error = QueryFailure;
}

impl Handler<ListReviewerCandidates<'_>> for Core {
    fn handle(&mut self, ListReviewerCandidates(payload): ListReviewerCandidates<'_>) -> Result<Value, QueryFailure> {
        let target = self.target("reviewerCandidates", payload)?;
        let pr = self.view("reviewerCandidates", &target, Self::number(payload)?)?;
        let requested: Vec<&str> = pr["reviewers"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        let users = self.ask_hosted("reviewerCandidates", &target, "pr.reviewerCandidates", json!({}))?;
        let candidates: Vec<Value> = users["users"].as_array().into_iter().flatten().filter_map(|u| {
            let login = text(u, "login")?;
            Some(json!({"login": login, "name": u["name"], "avatarUrl": null, "id": login, "kind": "user", "isRequested": requested.contains(&login)}))
        }).collect();
        Ok(json!({"candidates": candidates, "truncated": false}))
    }
}

/// `pullRequests.stack`: the native stack the pull request is in, its layers bottom to top; null when the host says it is in none.
pub struct ReadStack<'a>(pub &'a Value);

impl Message for ReadStack<'_> {
    type Output = Value;
    type Error = QueryFailure;
}

impl Handler<ReadStack<'_>> for Core {
    fn handle(&mut self, ReadStack(payload): ReadStack<'_>) -> Result<Value, QueryFailure> {
        let target = self.target("stack", payload)?;
        let answer = self.ask_hosted("stack", &target, "pr.stack", json!({"number": Self::number(payload)?}))?;
        let stack = &answer["stack"];
        if stack.is_null() {
            return Ok(Value::Null);
        }
        let layers: Vec<Value> = stack["layers"].as_array().into_iter().flatten().map(|l| {
            let mut layer = json!({"number": l["number"], "headBranch": l["head_ref"], "state": l["state"]});
            for (key, from) in [("title", "title"), ("headSha", "head_sha")] {
                if let Some(v) = text(l, from) {
                    layer[key] = json!(v);
                }
            }
            if let Some(draft) = l["draft"].as_bool() {
                layer["isDraft"] = json!(draft);
            }
            layer
        }).collect();
        Ok(json!({"id": stack["id"], "number": stack["number"], "url": stack["url"], "base": stack["base"], "layers": layers}))
    }
}

/// The diff of a pull request, as the HTTP route and nothing else asks for it: the executor cuts it at its output cap and says so.
pub struct ReadPullRequestDiff<'a>(pub &'a Value);

impl Message for ReadPullRequestDiff<'_> {
    type Output = Value;
    type Error = QueryFailure;
}

impl Handler<ReadPullRequestDiff<'_>> for Core {
    fn handle(&mut self, ReadPullRequestDiff(payload): ReadPullRequestDiff<'_>) -> Result<Value, QueryFailure> {
        let target = self.target("diff", payload)?;
        let diff = self.ask_hosted("diff", &target, "pr.diff", json!({"number": Self::number(payload)?}))?;
        Ok(json!({"patch": diff["diff"].as_str().unwrap_or_default(), "truncated": diff["truncated"].as_bool().unwrap_or(false), "nextCursor": null}))
    }
}

/// `POST /api/pull-requests/diff`: the same read as an HTTP route, behind the environment gate (protocol, bearer, scope) with a bare 400 for a body the route's schema refuses.
pub struct DownloadPullRequestDiff<'a> {
    pub request: &'a EnvironmentRequest<'a>,
    pub body: &'a [u8],
}

impl Message for DownloadPullRequestDiff<'_> {
    type Output = Value;
    type Error = Refusal;
}

impl Handler<DownloadPullRequestDiff<'_>> for Core {
    fn handle(&mut self, DownloadPullRequestDiff { request, body }: DownloadPullRequestDiff<'_>) -> Result<Value, Refusal> {
        self.environment_gate("pullRequests.diff", request)?;
        let payload: Value = serde_json::from_slice(body).map_err(|_| Refusal::bare(400))?;
        self.run(ReadPullRequestDiff(&payload)).map_err(|failure| match failure {
            QueryFailure::Defect(_) => Refusal::bare(400),
            QueryFailure::Error(error) => Refusal { status: if error["_tag"] == UNAVAILABLE { 503 } else { 502 }, body: error },
        })
    }
}

/// `pullRequests.filesViewed`: the marks this server keeps in the agent API's `state` (the CLIs reach no host store of them).
pub struct ReadViewedFiles<'a>(pub &'a Value);

impl Message for ReadViewedFiles<'_> {
    type Output = Value;
    type Error = QueryFailure;
}

impl Handler<ReadViewedFiles<'_>> for Core {
    fn handle(&mut self, ReadViewedFiles(payload): ReadViewedFiles<'_>) -> Result<Value, QueryFailure> {
        self.project("filesViewed", payload)?;
        let files: Vec<Value> = self.viewed_files(payload)?.into_iter().map(|(path, state)| json!({"path": path, "state": state})).collect();
        Ok(json!({"files": files, "truncated": false}))
    }
}

impl Core {
    fn identity(&self, operation: &str, target: &Target) -> Result<Value, QueryFailure> {
        let status = self.ask_hosted(operation, target, "sourceControl.discover", json!({}))?;
        let provider = &status["providers"][0];
        match (provider["signed_in"].as_bool(), text(provider, "account")) {
            (Some(true), Some(account)) => Ok(json!({"accountId": account, "host": provider["host"], "provider": target.provider, "viewer": account})),
            _ => Err(failure(operation, target.provider, &AgentError::Refused { code: "PROVIDER_NOT_SIGNED_IN".into(), message: format!("the executor machine is not signed in to {}", host_of(target.provider, target.host.as_deref())) })),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_the_files_of_a_change_when_split_then_each_line_count_lands_in_the_kind_its_path_says_and_the_parts_add_up() {
        // Given files of every kind
        let files: Vec<Value> = [("src/a.rs", 5, 1), ("src/a.test.ts", 3, 0), ("mocks/m.ts", 2, 2), ("Cargo.lock", 9, 9), ("docs/x.md", 1, 0)].iter().map(|(p, a, d)| json!({"path": p, "additions": a, "deletions": d})).collect();
        // When split
        let split = breakdown(&files);
        // Then each part has its own and the totals are the files'
        assert_eq!((split["code"]["additions"].as_u64(), split["tests"]["additions"].as_u64(), split["mocks"]["deletions"].as_u64(), split["generated"]["additions"].as_u64(), split["docs"]["additions"].as_u64()), (Some(5), Some(3), Some(2), Some(9), Some(1)));
        let total: u64 = ["code", "tests", "mocks", "generated", "docs"].iter().map(|k| split[k]["additions"].as_u64().unwrap() + split[k]["deletions"].as_u64().unwrap()).sum();
        assert_eq!(total, files.iter().map(|f| f["additions"].as_u64().unwrap() + f["deletions"].as_u64().unwrap()).sum::<u64>());
    }
}
