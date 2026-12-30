use super::{turns::turn, Library, Problems};
use crate::domain::problem::{heading, Answer, Capture, Mode, Source};
use agent_api_proto::Event;
use remote_chat_agent_core::{
    application::engine::Engine,
    domain::types::{Body, Command, Message, Summary, Thread},
};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use tokio::sync::broadcast;

pub struct MobileChat {
    problems: Arc<Problems>,
    engine: Arc<Engine>,
}

fn path<'a>(library: &'a Library, tip: &'a Answer) -> Vec<&'a Answer> {
    let by_id: HashMap<_, _> = library.answers.iter().map(|a| (a.id.as_str(), a)).collect();
    let mut latest = HashMap::new();
    for a in library
        .answers
        .iter()
        .filter(|a| a.thread == tip.thread && a.status == "complete")
    {
        latest.insert(&a.question, a);
    }
    let mut seen = HashSet::new();
    let mut visited = HashSet::new();
    let mut result = Vec::new();
    let mut current = Some(tip);
    while let Some(answer) = current {
        if !visited.insert(&answer.id) {
            break;
        }
        if seen.insert(&answer.question) {
            let item = if answer.thread == tip.thread && answer.question != tip.question {
                latest.get(&answer.question).copied().unwrap_or(answer)
            } else {
                answer
            };
            result.push(item);
        }
        current = answer
            .parent
            .as_deref()
            .and_then(|id| by_id.get(id).copied());
    }
    result.reverse();
    result
}

fn label(library: &Library, first: &Answer) -> String {
    let source = first
        .base
        .as_ref()
        .or(first.parent.as_ref())
        .and_then(|id| library.answers.iter().find(|a| a.id == *id));
    let name = heading(&first.text, "Question")
        .filter(|s| !s.is_empty())
        .or_else(|| first.sources.last().map(|s| s.text.clone()))
        .unwrap_or_default();
    let name: String = name
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(80)
        .collect();
    let Some(parent) = source.filter(|a| a.thread != first.thread) else {
        return name;
    };
    let depth = path(library, parent).len();
    let kind = if first.base.is_some() {
        if first.level == 1 {
            "Optimized"
        } else {
            "Further optimized"
        }
    } else {
        "Fork"
    };
    format!("↳ {kind} from Q{depth} · {name}")
}

impl MobileChat {
    pub fn new(problems: Arc<Problems>, engine: Arc<Engine>) -> Self {
        Self { problems, engine }
    }
    pub fn subscribe(&self) -> broadcast::Receiver<Arc<Event>> {
        self.problems.events.subscribe()
    }
    pub fn contains(&self, id: &str) -> bool {
        self.problems.lock().tip(id).is_some()
    }

    pub fn select(&self, thread: &str) -> Result<(), String> {
        let id = self
            .problems
            .lock()
            .tip(thread)
            .filter(|a| !a.archived)
            .map(|a| a.id.clone());
        if let Some(id) = id {
            self.problems.act("problem.select", &json!({"id":id}))?;
        }
        Ok(())
    }

    pub fn summaries(&self) -> Vec<Summary> {
        let library = self.problems.lock();
        let mut threads = HashSet::new();
        library
            .answers
            .iter()
            .filter(|a| {
                a.status != "unavailable"
                    && (a.status == "complete" || a.parent.is_none() && a.base.is_none())
                    && threads.insert(&a.thread)
            })
            .filter_map(|a| {
                let mut summary = match self.engine.neutral_thread(&a.thread) {
                    Ok(Some(view)) => view.thread,
                    Ok(None) => return None,
                    Err(error) => {
                        tracing::warn!(event="reader.thread_summary_failed", %error);
                        return None;
                    }
                };
                if summary.deleted_at.is_some() {
                    return None;
                }
                summary.title = label(&library, a);
                Some(summary)
            })
            .collect()
    }

    pub fn thread(&self, id: &str) -> Result<Option<Thread>, String> {
        let library = self.problems.lock();
        let Some(tip) = library.tip(id) else {
            return Ok(None);
        };
        let Some(mut thread) = self.engine.get_thread(id)? else {
            return Ok(None);
        };
        if thread.deleted_at.is_some() {
            return Ok(None);
        }
        let chain = path(&library, tip);
        if let Some(first) = library
            .answers
            .iter()
            .find(|a| a.thread == id && a.status != "unavailable")
        {
            thread.title = label(&library, first);
        }
        thread.messages.clear();
        for answer in chain {
            let Some(source) = answer.sources.last() else {
                continue;
            };
            for (role, text, mid) in [
                ("user", source.text.clone(), answer.id.clone()),
                (
                    "assistant",
                    answer.text.clone(),
                    format!("reader-{}", turn(answer)),
                ),
            ] {
                if text.is_empty() {
                    continue;
                }
                thread.messages.push(Message {
                    id: mid,
                    role: role.into(),
                    text,
                    turn_id: Some(turn(answer)),
                    attachments: None,
                    created_at: thread.created_at.clone(),
                    updated_at: thread.updated_at.clone(),
                });
            }
        }
        Ok(Some(thread))
    }

    pub fn dispatch(&self, command: &Command) -> Option<Result<Value, String>> {
        let parent = self.problems.lock().tip(&command.thread_id)?.clone();
        let result = match &command.body {
            Body::TurnStart {
                message_id, text, ..
            } => {
                let at = parent.sources.last().map_or(1, |s| s.at.saturating_add(1));
                self.problems.capture(Capture {
                    id: message_id.clone(),
                    parent: Some(parent.id),
                    mode: Mode::Continue,
                    pseudo: false,
                    steer: false,
                    sources: vec![Source {
                        id: message_id.clone(),
                        kind: "chat".into(),
                        text: text.clone(),
                        at,
                        image: None,
                    }],
                })
            }
            Body::Archive | Body::Unarchive => self.problems.act(
                "problem.archive",
                &json!({"id":parent.id,"archived":matches!(command.body,Body::Archive)}),
            ),
            Body::Delete => self
                .problems
                .act("problem.delete", &json!({"id":parent.id})),
            _ => Err("Unsupported reader thread command".into()),
        };
        Some(
            result.map(|_| json!({"commandId":command.command_id,"status":"accepted","events":[]})),
        )
    }
}
