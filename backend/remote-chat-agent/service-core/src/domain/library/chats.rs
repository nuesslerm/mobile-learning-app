//! The answers as chats: the turns of a thread, what a chat is called, and how the chats that branch from one another are listed.
use super::{turn, Library};
use crate::domain::problem::{heading, Answer};
use remote_chat_agent_core::domain::types::{Message, Summary, Thread};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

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

/// The turns of a thread as question and answer; none while one is being written.
pub fn settled_turns(library: &Library, thread: &str) -> Option<Vec<[String; 2]>> {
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

/// Names the rows that are threads of the reader, drops those with nothing to show, and puts each branch under the chat it came from.
pub fn decorate(library: &Library, rows: &mut Vec<Value>, field: &str) {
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

/// The answers that are a chat of their own, each the first of its thread.
pub fn firsts(library: &Library) -> impl Iterator<Item = &Answer> {
    let mut threads = HashSet::new();
    library.answers.iter().filter(move |a| a.status != "unavailable" && (a.status == "complete" || a.parent.is_none() && a.base.is_none()) && threads.insert(&a.thread))
}

/// The row of a chat, under the name the reader gives it; none for a deleted thread.
pub fn summarised(library: &Library, first: &Answer, mut summary: Summary) -> Option<Summary> {
    if summary.deleted_at.is_some() {
        return None;
    }
    summary.title = label(library, first);
    Some(summary)
}

/// The thread with the reader's name and its turns up to `tip`, in place of what the engine recorded; none for a deleted thread.
pub fn restored(library: &Library, tip: &Answer, mut thread: Thread) -> Option<Thread> {
    if thread.deleted_at.is_some() {
        return None;
    }
    if let Some(first) = library.answers.iter().find(|a| a.thread == tip.thread && a.status != "unavailable") {
        thread.title = label(library, first);
    }
    thread.messages.clear();
    for (answer, question) in chat_path(library, tip) {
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
    Some(thread)
}
