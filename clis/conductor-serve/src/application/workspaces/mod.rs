use super::exchange::Exchange;
use super::ports::{Agent, State, Write};
use crate::domain::operation::Mapped;
use agent_api_workspace::worktrees::WORKTREE_CREATE;
use serde_json::json;
use use_case::blocking::{Handler, Message};

pub struct CreateWorkspace<'a> {
    pub id: &'a str,
    pub project: &'a str,
    pub name: &'a str,
    pub branch: &'a str,
    pub base: Option<&'a str>,
    pub path: &'a str,
}

impl Message for CreateWorkspace<'_> {
    type Output = Mapped;
    type Error = String;
}

pub struct CreateWorkspaceHandler<'a> {
    exchange: Exchange<'a>,
    project: &'a str,
    repository: &'a str,
}

impl<'a> CreateWorkspaceHandler<'a> {
    /// `project` is the one desktop project served, `repository` its checkout at the agent service.
    pub fn new(agent: &'a mut dyn Agent, state: &'a mut dyn State, project: &'a str, repository: &'a str) -> Self {
        Self { exchange: Exchange { agent, state }, project, repository }
    }
}

impl Handler<CreateWorkspace<'_>> for CreateWorkspaceHandler<'_> {
    fn handle(&mut self, CreateWorkspace { id, project, name, branch, base, path }: CreateWorkspace<'_>) -> Result<Mapped, String> {
        if self.project != project {
            return Err("Conductor project has no configured RCA repository".into());
        }
        let params = json!({"workspace":self.repository,"worktree":name,"branch":branch,"base":base});
        self.exchange.write(
            Write::Workspace,
            id,
            WORKTREE_CREATE,
            params,
            json!({"path":path}),
        )?;
        Ok(Mapped::Forward)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::ports::{Claim, RequestTarget};
    use crate::domain::history::HistoryIdentity;
    use agent_api_proto::Method;
    use serde_json::Value;
    use std::collections::HashMap;
    use use_case::blocking::UseCase;

    #[derive(Default)]
    struct Calls(Vec<Value>);

    impl Agent for Calls {
        fn call(&mut self, _: Method, params: Value) -> Result<Value, String> {
            self.0.push(params);
            Ok(json!({"path":"/work/tree"}))
        }
    }

    /// Remembers one request, the way the store does: the same one again is answered from it, another one is a conflict.
    #[derive(Default)]
    struct OneRequest(Option<(Value, Option<Value>)>);

    impl State for OneRequest {
        fn claim(&mut self, _: Write, _: &str, request: &Value) -> Result<Claim, String> {
            match &self.0 {
                None => {
                    self.0 = Some((request.clone(), None));
                    Ok(Claim::Acquired)
                }
                Some((known, _)) if known != request => Ok(Claim::Conflict),
                Some((_, Some(result))) => Ok(Claim::Completed(result.clone())),
                Some((_, None)) => Ok(Claim::Pending),
            }
        }
        fn complete(&mut self, _: Write, _: &str, result: &Value, _: &Value) -> Result<(), String> {
            if let Some((_, slot)) = &mut self.0 {
                *slot = Some(result.clone());
            }
            Ok(())
        }
        fn result(&self, _: Write, _: &str) -> Result<Option<Value>, String> {
            Ok(None)
        }
        fn request_target(&self, _: i64) -> Result<Option<RequestTarget>, String> {
            Ok(None)
        }
        fn active_turn(&self, _: &str, _: &str) -> Result<Option<String>, String> {
            Ok(None)
        }
        fn history_identities(&self, _: &str) -> Result<HashMap<String, HistoryIdentity>, String> {
            Ok(HashMap::new())
        }
    }

    fn workspace<'a>(project: &'a str, branch: &'a str) -> CreateWorkspace<'a> {
        CreateWorkspace { id: "w1", project, name: "tree", branch, base: Some("main"), path: "/work/tree" }
    }

    #[test]
    fn a_repeated_request_reaches_the_agent_once_and_a_changed_one_is_refused() {
        // Given the use case over an agent and an empty store
        let (mut agent, mut state) = (Calls::default(), OneRequest::default());
        let mut create = UseCase::bind(CreateWorkspaceHandler::new(&mut agent, &mut state, "p1", "repo"));
        // When the same workspace is asked for twice, and then with another branch under the same id
        let answers = [create.run(workspace("p1", "a")), create.run(workspace("p1", "a")), create.run(workspace("p1", "b"))];
        // Then the first two are forwarded, the third is a conflict, and the agent saw one request
        assert_eq!(answers[..2], [Ok(Mapped::Forward), Ok(Mapped::Forward)]);
        assert!(answers[2].as_ref().unwrap_err().contains("Conflicting duplicate"), "{answers:?}");
        assert_eq!(agent.0, [json!({"workspace":"repo","worktree":"tree","branch":"a","base":"main"})]);
    }

    #[test]
    fn a_workspace_of_another_project_never_reaches_the_agent() {
        // Given the use case configured for one project
        let (mut agent, mut state) = (Calls::default(), OneRequest::default());
        let mut create = UseCase::bind(CreateWorkspaceHandler::new(&mut agent, &mut state, "p1", "repo"));
        // When a workspace of another project is asked for
        let answer = create.run(workspace("p2", "a"));
        // Then it is refused before anything is asked or stored
        assert!(answer.unwrap_err().contains("no configured RCA repository"));
        assert!(agent.0.is_empty() && state.0.is_none());
    }
}
