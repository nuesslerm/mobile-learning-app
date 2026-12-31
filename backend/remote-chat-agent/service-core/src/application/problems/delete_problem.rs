use crate::domain::library::Repeat;
use rca_group_agent::Command;
use serde_json::{json, Value};
use std::sync::Arc;
use super::Problems;
use use_case::blocking::{Handler, Message};

/// Deletes the problem of an answer with its captures and threads; its captures are not accepted again.
pub struct DeleteProblem {
    pub id: String,
    /// The thread that was deleted already.
    pub already: Option<String>,
}

impl Message for DeleteProblem {
    type Output = ();
    type Error = String;
}

pub struct DeleteProblemHandler<'a> {
    problems: &'a Arc<Problems>,
}

impl<'a> DeleteProblemHandler<'a> {
    pub fn new(problems: &'a Arc<Problems>) -> Self {
        Self { problems }
    }
}

impl Handler<DeleteProblem> for DeleteProblemHandler<'_> {
    fn handle(&mut self, DeleteProblem { id, already }: DeleteProblem) -> Result<(), String> {
        let owner = self.problems;
        let mut library = owner.lock();
        let problem = library.answer(&id)?.problem.clone();
        for source in library.answers.iter().filter(|a| a.problem == problem).flat_map(|a| &a.sources) {
            owner.store.set(&problem, &source.id, Value::Null)?;
        }
        owner.tell_threads(&library, &problem, already.as_deref(), || Command::Delete { only_if_unused: false })?;
        library.deselect(&problem);
        let removed: Vec<String> = library.answers.iter().filter(|a| a.problem == problem).map(|a| a.id.clone()).collect();
        for repeat in library.repeats.iter().filter(|r| removed.contains(&r.answer)) {
            owner.store.set(&problem, &repeat.source.id, Value::Null)?;
        }
        let (gone, kept): (Vec<Repeat>, Vec<Repeat>) = std::mem::take(&mut library.repeats).into_iter().partition(|r| removed.contains(&r.answer));
        library.repeats = kept;
        library.deleted.extend(gone.into_iter().map(|r| r.source.id));
        library.deleted.extend(removed);
        library.answers.retain(|a| a.problem != problem);
        owner.save(&library)?;
        owner.notify(&mut library, "problem.lifecycle", json!({"problem": problem, "deleted": true, "archived": true}));
        Ok(())
    }
}
