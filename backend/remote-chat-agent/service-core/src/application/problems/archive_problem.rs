use rca_group_agent::Command;
use serde_json::json;
use std::sync::Arc;
use super::Problems;
use use_case::blocking::{Handler, Message};

/// Archives the problem of an answer with its threads, or brings it back.
pub struct ArchiveProblem {
    pub id: String,
    pub archived: bool,
    /// The thread that was archived already.
    pub already: Option<String>,
}

impl Message for ArchiveProblem {
    type Output = ();
    type Error = String;
}

pub struct ArchiveProblemHandler<'a> {
    problems: &'a Arc<Problems>,
}

impl<'a> ArchiveProblemHandler<'a> {
    pub fn new(problems: &'a Arc<Problems>) -> Self {
        Self { problems }
    }
}

impl Handler<ArchiveProblem> for ArchiveProblemHandler<'_> {
    fn handle(&mut self, ArchiveProblem { id, archived, already }: ArchiveProblem) -> Result<(), String> {
        let mut library = self.problems.lock();
        let problem = library.answer(&id)?.problem.clone();
        self.problems.tell_threads(&library, &problem, already.as_deref(), || Command::Archive { archived })?;
        library.deselect(&problem);
        for answer in library.answers.iter_mut().filter(|a| a.problem == problem) {
            answer.archived = archived;
        }
        self.problems.save(&library)?;
        self.problems.notify(&mut library, "problem.lifecycle", json!({"problem": problem, "deleted": false, "archived": archived}));
        Ok(())
    }
}
