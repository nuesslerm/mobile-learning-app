use crate::application::problems::archive_problem::{ArchiveProblem, ArchiveProblemHandler};
use crate::application::problems::capture_problem::{CaptureProblem, CaptureProblemHandler};
use crate::application::problems::delete_problem::{DeleteProblem, DeleteProblemHandler};
use crate::application::problems::follow_library::{FollowLibrary, FollowLibraryHandler};
use crate::application::problems::read_destination::{ReadDestination, ReadDestinationHandler};
use crate::application::problems::read_library::{ReadLibrary, ReadLibraryHandler};
use crate::application::problems::read_source::{ReadSource, ReadSourceHandler};
use crate::application::problems::retry_answer::{RetryAnswer, RetryAnswerHandler};
use crate::application::problems::select_answer::{SelectAnswer, SelectAnswerHandler};
use crate::application::problems::Problems;
use crate::domain::problem::{Capture, Mode};
use agent_api_proto::{code, GroupName, Method, Response};
use async_trait::async_trait;
use rca_agent_core::{Call, Group, Served};
use serde_json::{json, Value};
use std::sync::Arc;
use use_case::{blocking, UseCase};

const GROUP: GroupName = GroupName::new("agent.problems");
const fn operation(name: &'static str) -> Served {
    Served::service(Method::new(GROUP, name), &[])
}
const METHODS: &[Served] = &[
    operation("problem.create"),
    operation("problem.capture"),
    operation("problem.get"),
    operation("problem.subscribe"),
    operation("problem.fork"),
    operation("problem.retry"),
    operation("problem.select"),
    operation("problem.destination"),
    operation("problem.archive"),
    operation("problem.delete"),
    operation("problem.source"),
];

pub struct ProblemGroup {
    problems: Arc<Problems>,
    capture: UseCase<CaptureProblem>,
    follow: UseCase<FollowLibrary>,
}

impl ProblemGroup {
    pub fn new(problems: Arc<Problems>) -> Self {
        Self { capture: UseCase::bind(CaptureProblemHandler::new(problems.clone())), follow: UseCase::bind(FollowLibraryHandler::new(problems.clone())), problems }
    }

    async fn request(&self, call: &Call<'_>) -> Result<Value, String> {
        match call.method.name() {
            "problem.destination" => {
                let Ok(selected) = blocking::UseCase::bind(ReadDestinationHandler::new(&self.problems)).run(ReadDestination);
                Ok(json!({"selected": selected}))
            }
            "problem.get" => {
                let Ok(library) = blocking::UseCase::bind(ReadLibraryHandler::new(&self.problems)).run(ReadLibrary);
                Ok(library)
            }
            "problem.subscribe" => {
                let Ok((library, changes)) = self.follow.run(FollowLibrary { sink: call.connection.sink() }).await;
                call.connection.follow(changes.topic, changes.job);
                Ok(library)
            }
            action @ ("problem.capture" | "problem.create" | "problem.fork") => {
                let mut capture: Capture = serde_json::from_value(call.params.clone()).map_err(|e| e.to_string())?;
                match action {
                    "problem.create" => capture.mode = Mode::New,
                    "problem.fork" => capture.mode = Mode::Fork,
                    _ => {}
                }
                self.capture.run(CaptureProblem(capture)).await
            }
            action => act(&self.problems, action, call.params),
        }
    }
}

/// What is asked of one answer the library has.
pub(super) fn act(problems: &Arc<Problems>, action: &str, params: &Value) -> Result<Value, String> {
    let text = |name: &str| params[name].as_str().map(str::to_owned);
    let id = text("id").ok_or("missing id")?;
    match action {
        "problem.source" => {
            let source = text("source").ok_or("missing source")?;
            return blocking::UseCase::bind(ReadSourceHandler::new(problems)).run(ReadSource { id, source });
        }
        "problem.select" => blocking::UseCase::bind(SelectAnswerHandler::new(problems)).run(SelectAnswer { id }),
        "problem.retry" => blocking::UseCase::bind(RetryAnswerHandler::new(problems)).run(RetryAnswer { id }),
        "problem.archive" => blocking::UseCase::bind(ArchiveProblemHandler::new(problems)).run(ArchiveProblem { id, archived: params["archived"].as_bool().unwrap_or(true), already: None }),
        "problem.delete" => blocking::UseCase::bind(DeleteProblemHandler::new(problems)).run(DeleteProblem { id, already: None }),
        _ => Err("invalid method".into()),
    }?;
    Ok(json!({"ok": true}))
}

pub(super) fn response(id: Value, answered: Result<Value, String>) -> Response {
    match answered {
        Ok(value) => Response::result(id, value),
        Err(why) => Response::error(id, code::INVALID_PARAMS, why),
    }
}

#[async_trait]
impl Group for ProblemGroup {
    fn name(&self) -> GroupName {
        GROUP
    }

    fn methods(&self) -> &[Served] {
        METHODS
    }

    async fn handle(&self, call: Call<'_>) -> Response {
        let answered = self.request(&call).await;
        response(call.id, answered)
    }
}
