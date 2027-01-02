//! Lists of pull requests, and the threads linked to them.
use crate::application::core::Core;
use crate::application::failure::{QueryFailure, field};
use crate::application::ports::Op;
use crate::application::pull_requests::hosted::{Target, VIEWED_SCOPE, actor, dashed, failure, host_of, labels, provider_of, text, when};
use serde_json::{Map, Value, json};
use use_case::blocking::{Handler, Message};

/// `pullRequests.list`: each project's pull requests, newest update first.
pub struct ListPullRequests<'a>(pub &'a Value);

impl Message for ListPullRequests<'_> {
    type Output = Value;
    type Error = QueryFailure;
}

impl Handler<ListPullRequests<'_>> for Core {
    fn handle(&mut self, ListPullRequests(payload): ListPullRequests<'_>) -> Result<Value, QueryFailure> {
        let ids: Vec<String> = payload["projectIds"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string).chain(text(payload, "projectId").map(str::to_string)).collect();
        let host = text(payload, "host").map(str::to_string);
        let provider = provider_of(host.as_deref());
        let filters = &payload["filters"];
        let state = text(payload, "state").unwrap_or("open");
        let query = json!({
            "state": state, "limit": payload["limit"].as_u64().map(|l| l.min(200)), "search": text(payload, "query"), "author": text(filters, "author"),
            "label": filters["labels"][0][0].as_str(),
        });
        let (mut entries, mut errors, mut viewers) = (Vec::new(), Vec::new(), Map::new());
        let projects = self.projects_named(&ids);
        let mut configured = projects.len() as u64;
        for project in projects {
            let target = Target { provider, host: host.clone(), repo: None, project };
            let fail = |e: QueryFailure, target: &Target| match e {
                QueryFailure::Error(v) => json!({"projectId": target.project.id, "projectTitle": target.project.title, "message": v["detail"].as_str().or(v["requirement"].as_str()).unwrap_or("the host refused")}),
                QueryFailure::Defect(m) => json!({"projectId": target.project.id, "projectTitle": target.project.title, "message": m}),
            };
            let repo = match self.ask_hosted("list", &target, "sourceControl.lookupRepository", json!({})) {
                Ok(answer) => text(&answer["repo"], "slug").unwrap_or_default().to_string(),
                Err(_) if self.has_no_remote(&target.project) => {
                    configured -= 1;
                    continue;
                }
                Err(e) => {
                    errors.push(fail(e, &target));
                    continue;
                }
            };
            let target = Target { repo: Some(repo.clone()), ..target };
            let viewer = self.account_of(&target);
            match self.ask_hosted("list", &target, "pr.list", query.clone()) {
                Ok(listed) => {
                    for pr in listed["prs"].as_array().into_iter().flatten() {
                        let mut entry = match self.summary_of(&target, pr, pr["number"].as_u64().unwrap_or(1)) {
                            Ok(entry) => entry,
                            Err(e) => {
                                errors.push(fail(e, &target));
                                continue;
                            }
                        };
                        let requested = viewer.as_deref().is_some_and(|account| pr["reviewers"].as_array().into_iter().flatten().any(|r| r.as_str().is_some_and(|r| r.eq_ignore_ascii_case(account))));
                        let map = entry.as_object_mut().expect("a summary is an object");
                        map.retain(|k, _| !["closedAt", "mergedAt", "changedFiles", "additions", "deletions", "reviewDecision"].contains(&k.as_str()));
                        map.extend([
                            ("host".to_string(), json!(host_of(provider, host.as_deref()))),
                            ("projectTitle".into(), json!(target.project.title)),
                            ("createdAt".into(), json!(when(&pr["created_at_ms"]))),
                            ("additions".into(), json!(0)),
                            ("deletions".into(), json!(0)),
                            ("viewerReviewRequested".into(), json!(requested)),
                            ("labels".into(), json!(labels(pr))),
                        ]);
                        if let Some(decision) = dashed(&pr["review_decision"]) {
                            map.insert("reviewDecision".into(), json!(decision));
                        }
                        entries.push(entry);
                    }
                }
                Err(e) => errors.push(fail(e, &target)),
            }
            if let (false, Some(account)) = (viewers.contains_key(&host_of(provider, host.as_deref())), viewer) {
                viewers.insert(host_of(provider, host.as_deref()), json!(account));
            }
        }
        let providers = if configured == 0 { vec![] } else { vec![json!({"host": host_of(provider, host.as_deref()), "kind": provider, "searchesOnHost": true, "projectCount": configured, "configured": errors.len() as u64 != configured, "detail": null})] };
        Ok(json!({"viewers": viewers, "providers": providers, "entries": entries, "errors": errors, "truncated": false, "nextCursors": {}}))
    }
}

/// `pullRequests.listStats`: the line counts of each pull request, from its files.
pub struct ReadListStats<'a>(pub &'a Value);

impl Message for ReadListStats<'_> {
    type Output = Value;
    type Error = QueryFailure;
}

impl Handler<ReadListStats<'_>> for Core {
    fn handle(&mut self, ReadListStats(payload): ReadListStats<'_>) -> Result<Value, QueryFailure> {
        let mut stats = Vec::new();
        for reference in payload["refs"].as_array().into_iter().flatten() {
            let Ok(target) = self.target("listStats", reference) else { continue };
            let files = self.ask_hosted("listStats", &target, "pr.files", json!({"number": Self::number(reference)?}))?;
            let sum = |key: &str| files["files"].as_array().into_iter().flatten().map(|f| f[key].as_u64().unwrap_or(0)).sum::<u64>();
            stats.push(json!({"projectId": target.project.id, "repository": target.repo.clone().unwrap_or_default(), "number": Self::number(reference)?, "additions": sum("additions"), "deletions": sum("deletions")}));
        }
        Ok(json!({"stats": stats}))
    }
}

/// `pullRequests.filterOptions`: the labels the repositories define, or the accounts that can be asked to review in them.
pub struct ReadFilterOptions<'a>(pub &'a Value);

impl Message for ReadFilterOptions<'_> {
    type Output = Value;
    type Error = QueryFailure;
}

impl Handler<ReadFilterOptions<'_>> for Core {
    fn handle(&mut self, ReadFilterOptions(payload): ReadFilterOptions<'_>) -> Result<Value, QueryFailure> {
        let ids: Vec<String> = payload["projectIds"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string).chain(text(payload, "projectId").map(str::to_string)).collect();
        let host = text(payload, "host").map(str::to_string);
        let (mut found_labels, mut authors): (Vec<Value>, Vec<Value>) = (Vec::new(), Vec::new());
        let query = text(payload, "query").map(str::to_lowercase);
        let wanted = |name: &str| query.as_ref().is_none_or(|q| name.to_lowercase().contains(q));
        for project in self.projects_named(&ids) {
            let target = Target { provider: provider_of(host.as_deref()), host: host.clone(), repo: None, project };
            let repo = match self.ask_hosted("filterOptions", &target, "sourceControl.lookupRepository", json!({})) {
                Err(_) if self.has_no_remote(&target.project) => continue,
                other => other?,
            };
            let target = Target { repo: text(&repo["repo"], "slug").map(str::to_string), ..target };
            if text(payload, "kind") == Some("authors") {
                let users = self.ask_hosted("filterOptions", &target, "pr.reviewerCandidates", json!({}))?;
                authors.extend(users["users"].as_array().into_iter().flatten().filter_map(|u| text(u, "login")).filter(|l| wanted(l)).map(|l| actor(Some(l))));
            } else {
                let defined = self.ask_hosted("filterOptions", &target, "pr.labelCandidates", json!({}))?;
                found_labels.extend(defined["labels"].as_array().into_iter().flatten().filter_map(|l| text(l, "name").filter(|n| wanted(n)).map(|n| json!({"name": n, "color": l["color"]}))));
            }
        }
        found_labels.dedup_by(|a, b| a["name"] == b["name"]);
        authors.dedup_by(|a, b| a["login"] == b["login"]);
        Ok(json!({"labels": found_labels, "authors": authors, "references": [], "truncated": false}))
    }
}

/// `pullRequests.linkedThreads`: the threads that link the pull request, as the agent API's `state` records them.
pub struct ListLinkedThreads<'a>(pub &'a Value);

impl Message for ListLinkedThreads<'_> {
    type Output = Value;
    type Error = QueryFailure;
}

impl Handler<ListLinkedThreads<'_>> for Core {
    fn handle(&mut self, ListLinkedThreads(payload): ListLinkedThreads<'_>) -> Result<Value, QueryFailure> {
        let key = format!("pr.threads:{}:{}", field(payload, "repository")?, Self::number(payload)?);
        let stored = self.agent().run(&Op::StateGet { scope: VIEWED_SCOPE.into(), key }).map_err(|e| failure("linkedThreads", "github", &e))?;
        let rows: Vec<Value> = stored["value"].as_array().into_iter().flatten().filter_map(Value::as_str).filter_map(|id| {
            self.engine().read(|state| {
                let shell = state.threads.get(id)?;
                Some(json!({"id": id, "projectId": shell["projectId"], "title": shell["title"], "archivedAt": shell["archivedAt"]}))
            })
        }).collect();
        Ok(json!({"threads": rows}))
    }
}
