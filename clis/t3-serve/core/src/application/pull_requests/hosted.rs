//! What every pull request use case shares: the project and host it is about, and the way from the agent API's `hosted.pr` answers (the
//! executor's own `gh` and `glab`, with the machine's own sign-in: t3 serve holds no token and runs no CLI) to T3's wire. A field with no source is
//! absent or empty, never invented.
use crate::application::core::Core;
use crate::application::failure::{QueryFailure, field};
use crate::application::ports::{AgentError, Op};
use serde_json::{Map, Value, json};
use t3_contracts::time::iso;

pub(crate) const UNAVAILABLE: &str = "PullRequestUnavailableError";

pub(crate) const OPERATION: &str = "PullRequestOperationError";

const DEFAULT_HOSTS: [&str; 2] = ["github.com", "gitlab.com"];

/// The files viewed marks the server keeps (the host has no store the CLIs reach), by pull request.
pub(crate) const VIEWED_SCOPE: &str = "t3";

/// The provider a host belongs to: GitLab's names say so, every other host is GitHub's (Enterprise included).
pub(crate) fn provider_of(host: Option<&str>) -> &'static str {
    if host.is_some_and(|h| h.contains("gitlab")) {
        "gitlab"
    } else {
        "github"
    }
}

pub(crate) fn host_of(provider: &str, host: Option<&str>) -> String {
    host.map_or_else(|| if provider == "gitlab" { "gitlab.com" } else { "github.com" }.to_string(), str::to_string)
}

/// The failure of a request of the hosted group as the RPC declares it: the executor's missing CLI and missing sign-in are the unavailable
/// error with the reasons T3 names them, everything else is an operation error.
pub(crate) fn failure(operation: &str, provider: &str, e: &AgentError) -> QueryFailure {
    let message = e.message();
    let detail = if message.trim().is_empty() { "the executor refused without saying why".to_string() } else { message };
    let code = if let AgentError::Refused { code, .. } = e { code.as_str() } else { "" };
    let unavailable = |reason: &str| QueryFailure::Error(json!({"_tag": UNAVAILABLE, "reason": reason, "provider": provider, "requirement": detail}));
    match code {
        "CLI_NOT_INSTALLED" => unavailable("cli-missing"),
        "PROVIDER_NOT_SIGNED_IN" => unavailable("cli-unauthenticated"),
        "NOT_FOUND" => QueryFailure::Error(json!({"_tag": OPERATION, "operation": operation, "detail": detail, "reason": "not-found"})),
        _ => QueryFailure::Error(json!({"_tag": OPERATION, "operation": operation, "detail": detail})),
    }
}

pub(crate) fn refuse(operation: &str, detail: &str) -> QueryFailure {
    QueryFailure::Error(json!({"_tag": OPERATION, "operation": operation, "detail": detail}))
}

pub(crate) fn text<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key).and_then(Value::as_str).filter(|s| !s.is_empty())
}

pub(crate) fn actor(login: Option<&str>) -> Value {
    login.map_or(Value::Null, |l| json!({"login": l, "name": null, "avatarUrl": null}))
}

pub(crate) fn labels(pr: &Value) -> Vec<Value> {
    pr["labels"].as_array().into_iter().flatten().filter_map(Value::as_str).map(|name| json!({"name": name, "color": null})).collect()
}

pub(crate) fn when(ms: &Value) -> String {
    iso(ms.as_i64().unwrap_or(0))
}

fn when_or_null(ms: &Value) -> Value {
    ms.as_i64().map_or(Value::Null, |m| json!(iso(m)))
}

/// `changes-requested` for the neutral `changes_requested`.
pub(crate) fn dashed(value: &Value) -> Option<String> {
    value.as_str().map(|s| s.replace('_', "-"))
}

fn check_status(state: &str) -> &'static str {
    match state {
        "pass" => "success",
        "fail" => "failure",
        "cancel" => "cancelled",
        "skipped" => "skipped",
        _ => "pending",
    }
}

pub(crate) fn check_rows(checks: &Value) -> Vec<Value> {
    checks["checks"].as_array().into_iter().flatten().filter_map(|c| Some(json!({"name": text(c, "name")?, "status": check_status(c["state"].as_str().unwrap_or("")), "description": text(c, "workflow"), "url": text(c, "url")}))).collect()
}

/// What the phone may offer for a provider: only what the executor's actions do.
pub(crate) fn capabilities(provider: &str) -> (Value, Value) {
    let github = provider == "github";
    let verdicts = if github { json!(["comment", "approve", "request-changes"]) } else { json!(["comment", "approve"]) };
    let methods = if github { json!(["merge", "squash", "rebase"]) } else { json!(["merge", "squash"]) };
    let actions = json!(["merge", "ready", "draft", "update-branch", "enable-auto-merge"]);
    let caps = json!({
        "diff": true, "comment": true, "actions": actions, "mergeMethods": methods, "updateMethods": ["merge", "rebase"], "search": true, "reactions": true, "labels": true,
        "review": {"inlineComment": false, "reply": true, "resolve": true, "verdicts": verdicts},
        "reviewers": {"request": true, "listCandidates": true}, "edit": {"changeRequest": true, "comment": true},
    });
    let permissions = json!({"actions": actions, "comment": true, "resolve": true, "verdicts": verdicts, "requestReviewers": true, "updateMethods": ["merge", "rebase"], "labels": true, "editChangeRequest": true});
    (caps, permissions)
}

/// A project of the phone's list and where its files are.
#[derive(Clone)]
pub(crate) struct Project {
    pub id: String,
    pub title: String,
    pub root: String,
}

/// A pull request or a repository of a project, as a request of the hosted group names it.
#[derive(Clone)]
pub(crate) struct Target {
    pub project: Project,
    pub provider: &'static str,
    pub host: Option<String>,
    pub repo: Option<String>,
}

impl Target {
    /// The params every request of the group takes: the provider, a self-hosted host and the repository (the project's remote when none).
    fn params(&self, extra: Value) -> Value {
        let mut params = json!({"provider": self.provider});
        if let Some(host) = self.host.as_deref().filter(|h| !DEFAULT_HOSTS.contains(h)) {
            params["host"] = json!(host);
        }
        if let Some(repo) = &self.repo {
            params["repo"] = json!(repo);
        }
        if let (Some(into), Some(from)) = (params.as_object_mut(), extra.as_object()) {
            into.extend(from.iter().filter(|(_, v)| !v.is_null()).map(|(k, v)| (k.clone(), v.clone())));
        }
        params
    }
}

impl Core {
    pub(crate) fn projects_named(&self, ids: &[String]) -> Vec<Project> {
        self.engine().read(|state| {
            state
                .projects
                .iter()
                .filter(|(id, _)| ids.is_empty() || ids.contains(id))
                .filter_map(|(id, p)| Some(Project { id: id.clone(), title: p["title"].as_str().unwrap_or(id).to_string(), root: p["workspaceRoot"].as_str()?.to_string() }))
                .collect()
        })
    }

    /// The project a pull request reference names. A project the server lacks has no provider to serve it; a reference that names the account
    /// it expects is first routed by that account's identity, which no project can give (but `routing` and `reportState` do not route first),
    /// and a review guide cannot tell the host of a pull request of no project.
    pub(crate) fn project(&self, operation: &str, reference: &Value) -> Result<Project, QueryFailure> {
        let id = field(reference, "projectId")?;
        self.projects_named(&[id.to_string()]).into_iter().next().ok_or_else(|| {
            let routed_first = text(reference, "expectedAccountId").is_some() && !["routing", "reportState"].contains(&operation);
            if routed_first {
                QueryFailure::Error(json!({"_tag": OPERATION, "operation": "routeIdentity", "detail": "The signed-in account could not be verified before starting the operation."}))
            } else if operation == "reviewGuide" {
                QueryFailure::Error(json!({"_tag": OPERATION, "operation": operation, "detail": "Could not identify this pull request's host."}))
            } else {
                QueryFailure::Error(json!({"_tag": UNAVAILABLE, "reason": "provider-unsupported"}))
            }
        })
    }

    /// A project whose directory has no remote has no repository identity for a provider to serve, so a list whose repository lookup failed
    /// leaves it out as T3 does, instead of reporting the lookup's failure for it.
    pub(crate) fn has_no_remote(&self, project: &Project) -> bool {
        self.agent().run(&Op::GitUpstream { root: project.root.clone() }).is_ok_and(|u| u["remotes"].as_array().is_some_and(Vec::is_empty))
    }

    /// The pull request a `PullRequestRef` names: its project's directory, its provider and repository.
    pub(crate) fn target(&self, operation: &str, payload: &Value) -> Result<Target, QueryFailure> {
        let project = self.project(operation, payload)?;
        let host = text(payload, "host").map(str::to_string);
        Ok(Target { provider: provider_of(host.as_deref()), host, repo: text(payload, "repository").map(str::to_string), project })
    }

    pub(crate) fn number(payload: &Value) -> Result<u64, QueryFailure> {
        payload.get("number").and_then(Value::as_u64).filter(|n| *n > 0).ok_or_else(|| QueryFailure::Defect("Missing key\n  at [\"number\"]".to_string()))
    }

    pub(crate) fn ask_hosted(&self, operation: &str, target: &Target, method: &'static str, extra: Value) -> Result<Value, QueryFailure> {
        self.agent().run(&Op::Hosted { method, root: target.project.root.clone(), params: target.params(extra) }).map_err(|e| failure(operation, target.provider, &e))
    }

    /// The pull request's own read and its number as the next request's params.
    pub(crate) fn view(&self, operation: &str, target: &Target, number: u64) -> Result<Value, QueryFailure> {
        Ok(self.ask_hosted(operation, target, "pr.view", json!({"number": number}))?["pr"].clone())
    }

    pub(crate) fn account_of(&self, target: &Target) -> Option<String> {
        let status = self.agent().run(&Op::Hosted { method: "sourceControl.discover", root: target.project.root.clone(), params: target.params(json!({})) }).ok()?;
        status["providers"][0]["account"].as_str().map(str::to_string)
    }

    pub(crate) fn summary_of(&self, target: &Target, pr: &Value, number: u64) -> Result<Value, QueryFailure> {
        let url = text(pr, "url").ok_or_else(|| refuse("summary", "the host gave a pull request without a url"))?;
        let mut summary = Map::new();
        let repository = target.repo.clone().unwrap_or_default();
        summary.extend([
            ("provider".to_string(), json!(target.provider)),
            ("projectId".into(), json!(target.project.id)),
            ("repository".into(), json!(repository)),
            ("number".into(), json!(number)),
            ("title".into(), json!(text(pr, "title").unwrap_or("(untitled)"))),
            ("url".into(), json!(url)),
            ("state".into(), json!(text(pr, "state").unwrap_or("open"))),
            ("isDraft".into(), json!(pr["draft"].as_bool().unwrap_or(false))),
            ("headBranch".into(), json!(text(pr, "head_ref").unwrap_or_default())),
            ("baseBranch".into(), json!(text(pr, "base_ref").unwrap_or_default())),
            ("closedAt".into(), when_or_null(&pr["closed_at_ms"])),
            ("mergedAt".into(), when_or_null(&pr["merged_at_ms"])),
            ("updatedAt".into(), json!(when(&pr["updated_at_ms"]))),
            ("author".into(), actor(text(pr, "author"))),
            ("mergeability".into(), json!(text(pr, "mergeable").unwrap_or("unknown"))),
        ]);
        for (key, from) in [("additions", "additions"), ("deletions", "deletions"), ("changedFiles", "changed_files")] {
            if let Some(n) = pr[from].as_u64() {
                summary.insert(key.into(), json!(n));
            }
        }
        if let Some(decision) = dashed(&pr["review_decision"]) {
            summary.insert("reviewDecision".into(), json!(decision));
        }
        Ok(Value::Object(summary))
    }

    pub(crate) fn viewed_files(&self, payload: &Value) -> Result<Map<String, Value>, QueryFailure> {
        let stored = self.agent().run(&Op::StateGet { scope: VIEWED_SCOPE.into(), key: self.viewed_key(payload)? }).map_err(|e| failure("filesViewed", "github", &e))?;
        Ok(stored["value"].as_object().cloned().unwrap_or_default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_the_refusals_of_the_agent_api_when_mapped_then_a_missing_cli_and_a_missing_sign_in_are_the_unavailable_error_and_the_rest_an_operation_error() {
        let refused = |code: &str| failure("view", "github", &AgentError::Refused { code: code.into(), message: format!("{code} said so") });
        let tag = |f: QueryFailure| match f {
            QueryFailure::Error(v) => (v["_tag"].as_str().unwrap().to_string(), v["reason"].as_str().map(str::to_string)),
            QueryFailure::Defect(m) => panic!("{m}"),
        };
        assert_eq!(tag(refused("CLI_NOT_INSTALLED")), (UNAVAILABLE.to_string(), Some("cli-missing".to_string())));
        assert_eq!(tag(refused("PROVIDER_NOT_SIGNED_IN")), (UNAVAILABLE.to_string(), Some("cli-unauthenticated".to_string())));
        assert_eq!(tag(refused("NOT_FOUND")), (OPERATION.to_string(), Some("not-found".to_string())));
        assert_eq!(tag(refused("IO")), (OPERATION.to_string(), None));
    }

    #[test]
    fn given_a_host_when_its_provider_and_params_are_made_then_gitlab_names_say_gitlab_and_a_public_host_is_not_sent() {
        assert_eq!((provider_of(None), provider_of(Some("github.example.com")), provider_of(Some("gitlab.example.com"))), ("github", "github", "gitlab"));
        let target = |host: Option<&str>| Target { project: Project { id: "p".into(), title: "t".into(), root: "/r".into() }, provider: provider_of(host), host: host.map(str::to_string), repo: Some("o/n".into()) };
        assert_eq!(target(Some("github.com")).params(json!({"number": 3, "none": null})), json!({"provider": "github", "repo": "o/n", "number": 3}));
        assert_eq!(target(Some("gitlab.example.com")).params(json!({}))["host"], "gitlab.example.com");
    }
}
