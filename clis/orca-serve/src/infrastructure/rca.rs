//! `AgentApi` over rca's agent API (`GET /agent/v1/socket`, a device bearer), through `agent-api-client`. Each call opens a socket of its own; a
//! followed stream keeps one for as long as it lives.
use agent_api_client::{code, Client, Config, Error, Subscribe};
use agent_api_proto::{GroupName, Method, PROTOCOL};
use agent_api_service::{StatusResult, STATUS};
use orca_core::{AgentApi, AgentError, EventStream, ServiceStatus, StreamEvent};
use serde_json::{json, Value};

pub struct RcaAgent {
    authority: String,
    /// A device bearer: the one credential this server holds for rca (`wf rca bearers mint`).
    bearer: String,
}

/// The agent API groups this server's mapping crates need so far.
///
/// `workspace` is not here although `repo.list` is in it: the service lists a group only once every owner method of it is served
/// (`workspace.activate` and `repo.hooks` are not), and a method of an unlisted group still answers.
const BASE_GROUPS: &[&str] = &["service", "state"];

/// The groups of `BASE_GROUPS` and of every method a mapping crate declares in its `USES`, so a new method cannot drift from the startup check.
pub fn needed_groups() -> Vec<&'static str> {
    let mut groups: Vec<&'static str> = BASE_GROUPS.to_vec();
    for m in orca_map_workspace::USES.iter().chain(orca_map_agent::USES).chain(orca_map_terminal::USES).chain(orca_map_git::USES).chain(orca_map_accounts::USES).chain(orca_map_state::USES).chain(orca_map_hosted::USES).chain(orca_map_schedules::USES).chain(orca_map_browser::USES) {
        let g = m.group().as_str();
        if g != "workspace" && !groups.contains(&g) {
            groups.push(g);
        }
    }
    groups
}

fn failed(e: Error) -> AgentError {
    if e.from_service() {
        AgentError::Refused { code: e.code, message: e.message }
    } else {
        AgentError::Failed(e.to_string())
    }
}

enum StatusFailure {
    Request(Error),
    Decode(serde_json::Error),
}

impl StatusFailure {
    fn into_agent_error(self) -> AgentError {
        match self {
            Self::Request(error) => failed(error),
            Self::Decode(error) => AgentError::Failed(format!("service.status is unreadable: {error}")),
        }
    }
}

/// A stream on the one socket of its client, which reopens it and resumes after the last seq seen when it drops.
struct Followed {
    client: Client,
}

impl EventStream for Followed {
    fn next(&mut self, wait: std::time::Duration) -> Result<Option<StreamEvent>, AgentError> {
        Ok(self.client.next_event(wait).map_err(failed)?.map(|e| StreamEvent { seq: e.seq, kind: e.kind, data: Value::Object(e.data) }))
    }
}

impl RcaAgent {
    pub fn new(url: &str, bearer: &str) -> Self {
        Self { authority: url.trim_start_matches("ws://").trim_start_matches("http://").trim_end_matches('/').to_string(), bearer: bearer.to_string() }
    }

    fn open_client(&self) -> Result<Client, Error> {
        Client::connect(Config::new(format!("ws://{}", self.authority), self.bearer.clone()))
    }

    fn open(&self) -> Result<Client, AgentError> {
        self.open_client().map_err(failed)
    }

    fn read_status(&self) -> Result<ServiceStatus, StatusFailure> {
        let result = self.open_client()
            .and_then(|mut client| client.call(STATUS, json!({})))
            .map_err(StatusFailure::Request)?;
        let s: StatusResult = serde_json::from_value(result).map_err(StatusFailure::Decode)?;
        Ok(ServiceStatus { protocol: s.protocol, version: s.version, commit: s.commit, groups: s.groups })
    }

    fn startup_error(&self, error: StatusFailure) -> String {
        format!("rca at {} did not answer its agent API: {}", self.authority, error.into_agent_error())
    }

    /// Retries while rca cannot answer during tailnet startup. Bearer denial, protocol incompatibility and missing groups are final.
    pub fn check_waiting(&self, attempts: u32, pause: std::time::Duration) -> Result<(), String> {
        let policy = waits::Backoff { first: pause, longest: pause, attempts };
        let checked = waits::retry("the rca answers its agent API", policy, || match self.read_status() {
            Ok(status) => Ok(Self::check_status(status)),
            Err(error) if matches!(&error, StatusFailure::Request(cause) if cause.code == code::UNAUTHORIZED) => {
                Ok(Err(self.startup_error(error)))
            }
            Err(error) => Err(self.startup_error(error)),
        });
        checked.unwrap_or_else(|spent| Err(spent.last))
    }

    /// Refuses at startup a service that speaks another protocol or lacks a group this server needs, instead of failing on the first request.
    pub fn check(&self) -> Result<(), String> {
        Self::check_status(self.read_status().map_err(|error| self.startup_error(error))?)
    }

    fn check_status(status: ServiceStatus) -> Result<(), String> {
        if status.protocol != PROTOCOL {
            return Err(format!("rca speaks agent API protocol {}, this orca-serve speaks {PROTOCOL}: update one of them", status.protocol));
        }
        let missing: Vec<&str> = needed_groups().into_iter().filter(|g| !status.groups.iter().any(|s| s == g)).collect();
        if missing.is_empty() {
            Ok(())
        } else {
            Err(format!("rca does not serve the agent API group(s) {} that orca-serve needs", missing.join(", ")))
        }
    }
}

impl AgentApi for RcaAgent {
    fn status(&self) -> Result<ServiceStatus, AgentError> {
        self.read_status().map_err(StatusFailure::into_agent_error)
    }

    fn state_get(&self, scope: &str, key: &str) -> Result<Option<Value>, AgentError> {
        let result = self.open()?.call(agent_api_state::GET, json!({"scope": scope, "key": key})).map_err(failed)?;
        Ok(result.get("value").filter(|v| !v.is_null()).cloned())
    }

    fn request(&self, method: &'static str, params: Value) -> Result<Value, AgentError> {
        // The client sends the method's name only; the group of a `Method` is for the service's side.
        self.open()?.call(Method::new(GroupName::new("orca"), method), params).map_err(failed)
    }

    fn follow(&self, method: &'static str, topic: &str, params: Value, seq_param: &'static str) -> Result<(Value, Box<dyn EventStream>), AgentError> {
        let mut client = self.open()?;
        let answer = client.subscribe(Subscribe::new(topic, Method::new(GroupName::new("orca"), method), params, seq_param)).map_err(failed)?;
        Ok((answer, Box::new(Followed { client })))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    fn closed_port_authority() -> String {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.local_addr().unwrap().to_string()
    }

    #[test]
    fn given_an_rca_that_does_not_answer_when_checked_waiting_then_it_retries_every_pause_and_then_reports_the_last_error() {
        let rca = RcaAgent::new(&closed_port_authority(), "bearer");
        let (attempts, pause) = (3_u32, Duration::from_millis(80));
        let started = Instant::now();
        let outcome = rca.check_waiting(attempts, pause);
        let waited = started.elapsed();
        assert!(outcome.unwrap_err().contains("did not answer its agent API"));
        assert!(waited >= pause * (attempts - 1), "waited only {waited:?}");
    }
}
