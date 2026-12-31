use super::{turns::turn, Library, Problems};
use crate::domain::problem::{heading, Answer, Capture, Mode, Source};
use agent_api_proto::Event;
use remote_chat_agent_core::{
    domain::types::{Body, Command, Message, Summary, Thread},
    infrastructure::engine::Engine,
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

fn chat_path<'a>(
    library: &'a Library,
    tip: &'a Answer,
) -> impl Iterator<Item = (&'a Answer, String)> {
    let mut seen = HashSet::new();
    let mut images = 0;
    let mut captures = 0;
    path(library, tip).into_iter().map(move |answer| {
        let mut lines = Vec::new();
        for source in &answer.sources {
            if !seen.insert(&source.id) {
                continue;
            }
            if source.desktop.is_some() {
                captures += 1;
                let label = match (source.kind.as_str(), source.ax()) {
                    ("image", Some(_)) => "Image and accessibility text",
                    ("image", None) => "Image",
                    _ => "Accessibility text",
                };
                let mut line = format!("Capture {captures} · {label}");
                if let Some(ax) = source.ax() {
                    ax.append_to(&mut line);
                }
                lines.push(line);
            } else if source.kind == "image" {
                images += 1;
                lines.push(format!("Screenshot {images} · {}", source.text));
            } else {
                lines.push(source.text.clone());
            }
        }
        (answer, lines.join("\n"))
    })
}

pub(super) fn settled_turns(library: &Library, thread: &str) -> Option<Vec<[String; 2]>> {
    let tip = library.tip(thread)?;
    if tip.status != "complete"
        || library
            .answers
            .iter()
            .any(|a| a.thread == thread && a.status == "working")
    {
        return None;
    }
    Some(
        chat_path(library, tip)
            .map(|(a, question)| [question, a.text.clone()])
            .collect(),
    )
}

fn label(library: &Library, first: &Answer) -> String {
    let source = first
        .base
        .as_ref()
        .or(first.parent.as_ref())
        .and_then(|id| library.answers.iter().find(|a| a.id == *id));
    let name = heading(
        &first.text,
        if first.base.is_some() {
            "Answer"
        } else {
            "Question"
        },
    )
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

pub(super) fn decorate(library: &Library, rows: &mut Vec<Value>, field: &str) {
    let mut first = HashMap::new();
    let mut tips = HashMap::new();
    for answer in &library.answers {
        first.entry(answer.thread.as_str()).or_insert(answer);
        if answer.status == "complete" && !answer.archived {
            let tip = tips.entry(answer.thread.as_str()).or_insert(answer);
            if answer.previous.is_none() || answer.question == tip.question {
                *tip = answer;
            }
        }
    }
    rows.retain_mut(|row| {
        let Some(id) = row[field].as_str() else {
            return true;
        };
        let Some(start) = first.get(id) else {
            return true;
        };
        let Some(tip) = tips.get(id) else {
            return false;
        };
        let parent = start
            .base
            .as_ref()
            .or(start.parent.as_ref())
            .and_then(|id| library.answers.iter().find(|a| a.id == *id));
        row["title"] = json!(label(library, start));
        row["reader"] = json!({"answer":tip.id, "question":tip.question, "level":tip.level,
            "read":tip.read, "parentThreadId":parent.map(|a| &a.thread)});
        true
    });
    let parent: HashMap<_, _> = rows
        .iter()
        .filter_map(|row| {
            Some((
                row[field].as_str()?.to_owned(),
                row["reader"]["parentThreadId"].as_str()?.to_owned(),
            ))
        })
        .collect();
    let order: HashMap<_, _> = library
        .answers
        .iter()
        .enumerate()
        .rev()
        .map(|(index, a)| (a.thread.as_str(), index))
        .collect();
    let mut groups = HashMap::new();
    let mut keys = HashMap::new();
    for (position, row) in rows.iter_mut().enumerate() {
        let Some(id) = row[field].as_str() else {
            continue;
        };
        let mut root = id;
        let mut branch = Vec::new();
        while let Some(next) = parent.get(root) {
            if branch.len() == parent.len() {
                break;
            }
            branch.push(order.get(root).copied().unwrap_or(position));
            root = next;
        }
        let group = *groups.entry(root.to_owned()).or_insert(position);
        branch.reverse();
        let indent = branch.len().saturating_sub(1);
        keys.insert(id.to_owned(), (group, branch));
        if indent > 0 {
            row["title"] = json!(format!(
                "{}{}",
                "  ".repeat(indent),
                row["title"].as_str().unwrap_or_default()
            ));
        }
    }
    rows.sort_by(|a, b| {
        let key = |row: &Value| keys.get(row[field].as_str().unwrap_or_default());
        key(a).cmp(&key(b))
    });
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
        let chain = chat_path(&library, tip);
        if let Some(first) = library
            .answers
            .iter()
            .find(|a| a.thread == id && a.status != "unavailable")
        {
            thread.title = label(&library, first);
        }
        thread.messages.clear();
        for (answer, question) in chain {
            for (role, text, mid) in [
                ("user", question, answer.id.clone()),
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
                    trial: Default::default(),
                    sources: vec![Source {
                        id: message_id.clone(),
                        kind: "chat".into(),
                        text: text.clone(),
                        at,
                        image: None,
                        desktop: None,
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
