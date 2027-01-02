use crate::domain::library::needs_retry;
use serde_json::json;
use std::sync::Arc;
use super::Problems;
use use_case::blocking::{Handler, Message};

/// Writes an answer anew that failed, was interrupted or lacks a part.
pub struct RetryAnswer {
    pub id: String,
}

impl Message for RetryAnswer {
    type Output = ();
    type Error = String;
}

pub struct RetryAnswerHandler<'a> {
    problems: &'a Arc<Problems>,
}

impl<'a> RetryAnswerHandler<'a> {
    pub fn new(problems: &'a Arc<Problems>) -> Self {
        Self { problems }
    }
}

impl Handler<RetryAnswer> for RetryAnswerHandler<'_> {
    fn handle(&mut self, RetryAnswer { id }: RetryAnswer) -> Result<(), String> {
        let mut library = self.problems.lock();
        let answer = library.answers.iter_mut().find(|a| a.id == id).ok_or("unknown answer")?;
        if answer.archived {
            return Err("archived problem".into());
        }
        if !needs_retry(answer) && !(answer.status == "complete" && !answer.missing.is_empty()) {
            return Err("not retryable".into());
        }
        answer.status = "working".into();
        answer.generation += 1;
        let entry = answer.clone();
        self.problems.save(&library)?;
        self.problems.notify(&mut library, "problem.answer", json!({"answer": entry}));
        self.problems.schedule(&library, entry, Default::default(), (self.problems.models.now)(), None);
        Ok(())
    }
}
