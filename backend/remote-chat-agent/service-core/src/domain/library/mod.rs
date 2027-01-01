//! The answers of the problem reader, and the rules that read them: which answer a thread is at, which one a repeated press belongs to, and what
//! they are as chats (`chats`) and in the order of their presses (`presses`).
use super::problem::{Answer, Source};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

pub mod chats;
pub mod presses;

#[derive(Serialize, Deserialize)]
pub struct Repeat {
    pub answer: String,
    pub source: Source,
}

#[derive(Default, Serialize, Deserialize)]
pub struct Library {
    pub answers: Vec<Answer>,
    pub selected: Option<String>,
    pub deleted: Vec<String>,
    #[serde(default)]
    pub repeats: Vec<Repeat>,
    pub seq: u64,
}

impl Library {
    /// The answer a thread is at: its newest question's, the failed ones only when there is no other.
    pub fn tip(&self, thread: &str) -> Option<&Answer> {
        let mut path = self
            .answers
            .iter()
            .filter(|a| a.thread == thread && a.status != "unavailable");
        path.clone()
            .filter(|a| a.status != "failed" || a.is_answered())
            .reduce(|current, next| {
                if next.previous.is_none() || next.question == current.question {
                    next
                } else {
                    current
                }
            })
            .or_else(|| path.next_back())
    }

    pub fn answer(&self, id: &str) -> Result<&Answer, String> {
        self.answers.iter().find(|a| a.id == id).ok_or_else(|| "unknown answer".into())
    }

    pub fn accepted(&self, id: &str) -> Option<&Answer> {
        let id = self
            .repeats
            .iter()
            .find(|r| r.source.id == id)
            .map_or(id, |r| r.answer.as_str());
        self.answers.iter().find(|a| a.id == id)
    }

    pub fn latest_revision<'a>(&'a self, selected: &'a Answer) -> &'a Answer {
        self.answers
            .iter()
            .rev()
            .find(|a| {
                a.thread == selected.thread
                    && a.question == selected.question
                    && a.status != "unavailable"
            })
            .unwrap_or(selected)
    }

    /// Selects nothing when the selected answer is one of `problem`.
    pub fn deselect(&mut self, problem: &str) {
        if self.answers.iter().any(|a| a.problem == problem && Some(&a.id) == self.selected.as_ref()) {
            self.selected = None;
        }
    }

    /// Where the answer of `entry` is, unless it was deleted or is being written anew.
    pub fn position(&self, entry: &Answer) -> Option<usize> {
        self
            .answers
            .iter()
            .position(|a| a.id == entry.id && a.generation == entry.generation)
    }
}

/// What a caller is told of a capture that became `answer`.
pub fn receipt(answer: &Answer) -> Value {
    json!({"thread":answer.thread,"turn":turn(answer),"id":answer.id,"problem":answer.problem})
}

pub fn needs_retry(answer: &Answer) -> bool {
    matches!(answer.status.as_str(), "failed" | "interrupted") && !answer.is_answered()
}

/// The turn of the thread an answer is written in.
pub fn turn(answer: &Answer) -> String {
    format!("{}-{}", answer.id, answer.generation)
}
