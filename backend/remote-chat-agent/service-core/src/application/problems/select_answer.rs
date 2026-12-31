use serde_json::json;
use std::sync::Arc;
use super::Problems;
use use_case::blocking::{Handler, Message};

/// Makes an answer the one the next capture is about, and its question read.
pub struct SelectAnswer {
    pub id: String,
}

impl Message for SelectAnswer {
    type Output = ();
    type Error = String;
}

pub struct SelectAnswerHandler<'a> {
    problems: &'a Arc<Problems>,
}

impl<'a> SelectAnswerHandler<'a> {
    pub fn new(problems: &'a Arc<Problems>) -> Self {
        Self { problems }
    }
}

impl Handler<SelectAnswer> for SelectAnswerHandler<'_> {
    fn handle(&mut self, SelectAnswer { id }: SelectAnswer) -> Result<(), String> {
        let mut library = self.problems.lock();
        let target = library.answer(&id)?.clone();
        if target.archived {
            return Err("archived problem".into());
        }
        library.selected = Some(id.clone());
        for answer in library.answers.iter_mut().filter(|a| a.question == target.question) {
            answer.read = true;
        }
        self.problems.save(&library)?;
        self.problems.notify(&mut library, "problem.selected", json!({"id": id, "question": target.question}));
        Ok(())
    }
}
