//! A repository cloned into a new project, with its progress.
use crate::application::core::Core;
use crate::application::failure::{QueryFailure, field};
use crate::application::ports::{AgentError, Follow};
use crate::application::pull_requests::hosted::provider_of;
use crate::application::pull_requests::source_control::{host_of, repository_error, repository_of, unregistered};
use crate::domain::command::Family;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::convert::Infallible;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use t3_contracts::time::iso;
use use_case::blocking::{Handler, Message};

const CLONES_KEY: &str = "projectClones";

/// What a clone of a project asked for, kept so it can be retried, cancelled and followed.
#[derive(Debug, Clone, PartialEq)]
struct CloneRecord {
    clone: String,
    provider: String,
    host: String,
    repo: String,
    destination: String,
    remote_url: String,
    started_ms: i64,
}

impl CloneRecord {
    fn to_json(&self) -> Value {
        json!({"clone": self.clone, "provider": self.provider, "host": self.host, "repo": self.repo, "destination": self.destination, "remoteUrl": self.remote_url, "startedMs": self.started_ms})
    }

    fn from_json(v: &Value) -> Option<CloneRecord> {
        let s = |k: &str| v[k].as_str().map(str::to_string);
        Some(CloneRecord { clone: s("clone")?, provider: s("provider")?, host: s("host")?, repo: s("repo")?, destination: s("destination")?, remote_url: s("remoteUrl")?, started_ms: v["startedMs"].as_i64()? })
    }
}

/// A clone's state as T3's snapshot. `now` stamps the end of one that ended.
fn snapshot(project: &str, record: &CloneRecord, state: &Value, now: i64) -> Value {
    let phase = match state["state"].as_str() {
        Some("done") => "done",
        Some("failed") => "failed",
        Some("cancelled") => "cancelled",
        _ => "running",
    };
    let error = (phase == "failed" || phase == "cancelled").then(|| state["detail"]["message"].as_str().unwrap_or(phase).chars().take(1000).collect::<String>());
    json!({
        "projectId": project, "remoteUrl": record.remote_url, "destinationPath": record.destination,
        "repository": {"provider": record.provider, "nameWithOwner": record.repo, "url": format!("https://{}/{}", record.host, record.repo), "sshUrl": format!("git@{}:{}.git", record.host, record.repo)},
        "phase": phase, "stage": if phase == "done" { "checkout" } else { "connecting" }, "percent": if phase == "done" { json!(100) } else { Value::Null }, "detail": null, "error": error,
        "startedAt": iso(record.started_ms), "endedAt": if phase == "running" { Value::Null } else { json!(iso(now)) }, "sequence": state["seq"].as_u64().unwrap_or(0),
    })
}

/// What the clone stream last told the app.
pub struct CloneFold {
    states: BTreeMap<String, Value>,
    last: Value,
}

/// `projectClone.start`: the project made on the destination and the clone started; the progress is the subscription's.
pub struct StartClone<'a>(pub &'a Value);

impl Message for StartClone<'_> {
    type Output = Value;
    type Error = QueryFailure;
}

impl Handler<StartClone<'_>> for Core {
    fn handle(&mut self, StartClone(payload): StartClone<'_>) -> Result<Value, QueryFailure> {
        let (project, title, destination) = (field(payload, "projectId")?, field(payload, "title")?, field(payload, "destinationPath")?);
        let named = payload["repository"].as_str().filter(|r| !r.is_empty());
        let remote = payload["remoteUrl"].as_str().filter(|r| !r.is_empty());
        let from_remote = remote.and_then(repository_of);
        let provider = payload["provider"].as_str().map(str::to_string).unwrap_or_else(|| provider_of(from_remote.as_ref().map(|(h, _)| h.as_str())).to_string());
        if named.is_some() || remote.is_some() {
            if let Some(refused) = unregistered(&provider, "cloneRepository", "getRepositoryCloneUrls") {
                return Err(refused);
            }
        }
        let (host, repo) = match (named, from_remote) {
            (Some(repo), found) => (found.map_or_else(|| host_of(&provider), |(h, _)| h), repo.to_string()),
            (None, Some((host, repo))) => (host, repo),
            (None, None) => return Err(repository_error(&provider, "cloneRepository", &AgentError::Failed("a clone needs a repository or a remote address".into()))),
        };
        let remote_url = remote.map_or_else(|| format!("https://{host}/{repo}.git"), str::to_string);
        let record = CloneRecord { clone: String::new(), provider: provider.clone(), host: host.clone(), repo: repo.clone(), destination: destination.to_string(), remote_url: remote_url.clone(), started_ms: 0 };
        let command = json!({"type": "project.create", "commandId": format!("clone-{project}"), "projectId": project, "title": title, "workspaceRoot": destination});
        self.engine().dispatch(Family::Project, &command).map_err(|_| repository_error(&provider, "cloneRepository", &AgentError::Failed(format!("the project {project} could not be made"))))?;
        self.start_clone(project, &record)?;
        Ok(json!({"projectId": project, "cwd": destination, "remoteUrl": remote_url, "repository": {"provider": provider, "nameWithOwner": repo, "url": format!("https://{host}/{repo}"), "sshUrl": format!("git@{host}:{repo}.git")}}))
    }
}

/// `projectClone.cancel`
pub struct CancelClone<'a>(pub &'a Value);

impl Message for CancelClone<'_> {
    type Output = Value;
    type Error = QueryFailure;
}

impl Handler<CancelClone<'_>> for Core {
    fn handle(&mut self, CancelClone(payload): CancelClone<'_>) -> Result<Value, QueryFailure> {
        let project = field(payload, "projectId")?;
        let Some(record) = self.clone_record(project) else { return Ok(json!({"applied": false})) };
        match self.hosted("clone.cancel", "", json!({"clone": record.clone})) {
            Ok(answer) => Ok(json!({"applied": answer["cancelled"].as_bool().unwrap_or(false)})),
            Err(e) => Err(QueryFailure::Error(json!({"_tag": "ExecutionHostError", "message": e.message()}))),
        }
    }
}

/// `projectClone.retry`: the clone started again with what it asked for.
pub struct RetryClone<'a>(pub &'a Value);

impl Message for RetryClone<'_> {
    type Output = Value;
    type Error = QueryFailure;
}

impl Handler<RetryClone<'_>> for Core {
    fn handle(&mut self, RetryClone(payload): RetryClone<'_>) -> Result<Value, QueryFailure> {
        let project = field(payload, "projectId")?;
        let Some(record) = self.clone_record(project) else { return Ok(json!({"applied": false})) };
        self.start_clone(project, &record)?;
        Ok(json!({"applied": true}))
    }
}

/// `subscribeProjectClones`: the snapshots of every clone this server started, now and after each change.
pub struct FollowClones;

impl Message for FollowClones {
    type Output = (CloneFold, Value);
    type Error = Infallible;
}

impl Handler<FollowClones> for Core {
    fn handle(&mut self, FollowClones: FollowClones) -> Result<(CloneFold, Value), Infallible> {
        let mut states = BTreeMap::new();
        for p in self.clone_index() {
            if let Some(record) = self.clone_record(&p) {
                if let Ok(state) = self.hosted("clone.status", "", json!({"clone": record.clone})) {
                    states.insert(record.clone, state);
                }
            }
        }
        let first = self.clone_list(&states);
        Ok((CloneFold { states, last: first.clone() }, first))
    }
}

impl Core {
    fn clone_index(&self) -> Vec<String> {
        self.recall(CLONES_KEY).and_then(|v| v.as_array().map(|a| a.iter().filter_map(|p| p.as_str().map(str::to_string)).collect())).unwrap_or_default()
    }

    fn clone_record(&self, project: &str) -> Option<CloneRecord> {
        CloneRecord::from_json(&self.recall(&format!("projectClone:{project}"))?)
    }

    fn start_clone(&self, project: &str, record: &CloneRecord) -> Result<CloneRecord, QueryFailure> {
        let started = self.hosted("clone.start", "", json!({"provider": record.provider, "host": record.host, "repo": record.repo, "dest": record.destination})).map_err(|e| repository_error(&record.provider, "cloneRepository", &e))?;
        let clone = started["clone"].as_str().ok_or_else(|| repository_error(&record.provider, "cloneRepository", &AgentError::Failed("the agent API started a clone with no id".into())))?;
        let record = CloneRecord { clone: clone.to_string(), started_ms: self.now_ms(), ..record.clone() };
        self.remember(&format!("projectClone:{project}"), &record.to_json());
        self.remember(&format!("projectClone.by:{clone}"), &json!(project));
        let mut index = self.clone_index();
        if !index.iter().any(|p| p == project) {
            index.push(project.to_string());
            self.remember(CLONES_KEY, &json!(index));
        }
        Ok(record)
    }

    fn clone_list(&self, states: &BTreeMap<String, Value>) -> Value {
        let now = self.now_ms();
        Value::Array(self.clone_index().iter().filter_map(|p| {
            let record = self.clone_record(p)?;
            let state = states.get(&record.clone)?;
            Some(snapshot(p, &record, state, now))
        }).collect())
    }

    /// Follows the clones on a thread of its own, sending the list again whenever a snapshot changed.
    pub(crate) fn follow_project_clones(&self, mut fold: CloneFold, id: Value, to: Sender<(Value, Value)>, stop: Arc<AtomicBool>) {
        let svc = self.clone();
        std::thread::spawn(move || {
            let result = svc.agent().clone_follow("", &mut |event| {
                if stop.load(Ordering::SeqCst) {
                    return Follow::Stop;
                }
                let Some(event) = event else { return Follow::Continue };
                if let Some(clone) = event["clone"].as_str() {
                    fold.states.insert(clone.to_string(), event.clone());
                }
                let list = svc.clone_list(&fold.states);
                if list != fold.last {
                    fold.last = list.clone();
                    if to.send((id.clone(), list)).is_err() {
                        return Follow::Stop;
                    }
                }
                Follow::Continue
            });
            if let Err(e) = result {
                svc.log("projectClone.follow.stopped", &[("message", e.message())]);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_the_states_a_clone_goes_through_when_made_snapshots_then_the_phase_follows_the_state_and_an_ended_one_has_an_end() {
        // Given a clone and the states the agent API logs for it
        let record = CloneRecord { clone: "c1".into(), provider: "github".into(), host: "github.com".into(), repo: "octo/hello".into(), destination: "/w/hello".into(), remote_url: "https://github.com/octo/hello.git".into(), started_ms: 1_000 };
        let at = |state: Value| snapshot("p1", &record, &state, 5_000);
        // When each state is made a snapshot
        let (running, done, failed) = (at(json!({"state": "running", "seq": 1})), at(json!({"state": "done", "seq": 2})), at(json!({"state": "failed", "seq": 3, "detail": {"message": "fatal: boom"}})));
        // Then the phase, the progress, the error and the end follow it
        assert_eq!((running["phase"].clone(), running["endedAt"].clone(), running["error"].clone()), (json!("running"), Value::Null, Value::Null));
        assert_eq!((done["phase"].clone(), done["percent"].clone(), done["endedAt"].is_string()), (json!("done"), json!(100), true));
        assert_eq!((failed["phase"].clone(), failed["error"].clone(), failed["sequence"].clone()), (json!("failed"), json!("fatal: boom"), json!(3)));
    }
}
