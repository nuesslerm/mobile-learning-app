//! The phone's home: its workspaces, their statuses and how each is shown.
use crate::application::core::{Core, Refusal};
use crate::application::mobile::checkouts::{upstream};
use crate::application::ports::{AgentError, Op};
use crate::domain::state::is_archived;
use serde::Deserialize;
use serde_json::{Map, Value, json};
use use_case::blocking::{Handler, Message};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CheckoutEdit {
    checkout: String,
    display_name: Option<String>,
    is_pinned: Option<bool>,
    is_unread: Option<bool>,
    workspace_status: Option<String>,
}

pub(crate) fn public_row(row: &Value) -> Value {
    let mut result = json!({"id": row["id"], "name": row["name"], "branch": row["branch"], "main": row["main"],
        "automaticName": row["automaticName"], "pinned": row["pinned"] == true, "unread": row["unread"] == true});
    if row["missing"] == true { result["missing"] = json!(true); }
    if let Some(status) = row["workspaceStatus"].as_str() {
        result["workspaceStatus"] = json!(status);
    }
    result
}

pub struct EditDisclosure<'a> {
    pub auth: Option<&'a str>,
    pub edit: Option<&'a Value>,
}

impl Message for EditDisclosure<'_> {
    type Output = Value;
    type Error = Refusal;
}

impl Handler<EditDisclosure<'_>> for Core {
    fn handle(&mut self, EditDisclosure { auth, edit }: EditDisclosure<'_>) -> Result<Value, Refusal> {
        let change = if let Some(body) = edit {
            self.scope_gate("mobile.workspaceDisclosure.set", auth, "orchestration:operate")?;
            let key = body["key"].as_str().filter(|s| !s.is_empty() && s.encode_utf16().count() <= 1024).ok_or_else(|| Refusal::bare(422))?;
            let collapsed = body["collapsed"].as_bool().ok_or_else(|| Refusal::bare(422))?;
            Some((key, collapsed))
        } else {
            self.read_gate("mobile.workspaceDisclosure.get", auth)?;
            None
        };
        let state = self.agent().run(&Op::StateGet { scope: "orca".into(), key: "ui".into() }).map_err(upstream)?;
        let mut current = state.get("value").cloned().ok_or_else(|| Refusal::bare(502))?;
        for _ in 0..8 {
            let mut ui = match &current {
                Value::Null => serde_json::Map::new(),
                Value::Object(ui) => ui.clone(),
                _ => return Err(Refusal::bare(502)),
            };
            let mut groups: Vec<String> = match ui.get("collapsedGroups") {
                None | Some(Value::Null) => Vec::new(),
                Some(value) => serde_json::from_value(value.clone()).map_err(|_| Refusal::bare(502))?,
            };
            let Some((key, collapsed)) = change else { return Ok(json!(groups)) };
            if groups.iter().any(|group| group == key) == collapsed {
                return Ok(json!(groups));
            }
            if collapsed { groups.push(key.to_owned()); } else { groups.retain(|group| group != key); }
            ui.insert("collapsedGroups".into(), json!(groups));
            let reply = self.agent().run(&Op::StateCompareAndSet {
                scope: "orca".into(), key: "ui".into(), expected: current, value: Value::Object(ui),
            }).map_err(upstream)?;
            match reply["applied"].as_bool() {
                Some(true) => return Ok(json!(groups)),
                Some(false) => current = reply.get("value").cloned().ok_or_else(|| Refusal::bare(502))?,
                None => return Err(Refusal::bare(502)),
            }
        }
        Err(Refusal::bare(409))
    }
}

pub struct ReadWorkspaceStatuses<'a>(pub Option<&'a str>);

impl Message for ReadWorkspaceStatuses<'_> {
    type Output = Value;
    type Error = Refusal;
}

impl Handler<ReadWorkspaceStatuses<'_>> for Core {
    fn handle(&mut self, ReadWorkspaceStatuses(auth): ReadWorkspaceStatuses<'_>) -> Result<Value, Refusal> {
        self.read_gate("mobile.workspaceStatuses", auth)?;
        self.workspace_statuses().map(Value::Array)
    }
}

pub struct EditWorkspace<'a> {
    pub auth: Option<&'a str>,
    pub body: Value,
}

impl Message for EditWorkspace<'_> {
    type Output = Value;
    type Error = Refusal;
}

impl Handler<EditWorkspace<'_>> for Core {
    fn handle(&mut self, EditWorkspace { auth, body }: EditWorkspace<'_>) -> Result<Value, Refusal> {
        self.scope_gate("mobile.workspaces.edit", auth, "orchestration:operate")?;
        let edit: CheckoutEdit = serde_json::from_value(body).map_err(|_| Refusal::bare(422))?;
        if edit.display_name.is_none() && edit.is_pinned.is_none() && edit.is_unread.is_none() && edit.workspace_status.is_none() {
            return Err(Refusal::bare(422));
        }
        let _guard = self
            .held()
            .workspace_edits
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        let catalog = self.agent().run(&Op::MobileWorktrees).map_err(upstream)?;
        let rows = catalog["checkouts"]
            .as_array()
            .ok_or_else(|| Refusal::bare(502))?;
        let row = rows
            .iter()
            .find(|r| r["id"] == edit.checkout)
            .ok_or_else(|| Refusal::bare(404))?;
        let key = format!("orca.worktree.{}", edit.checkout);
        let stored = self
            .agent()
            .run(&Op::StateGet {
                scope: "orca".into(),
                key: key.clone(),
            })
            .map_err(upstream)?;
        let mut meta = match &stored["value"] {
            Value::Null => Map::new(),
            Value::Object(map) => map.clone(),
            _ => return Err(Refusal::bare(502)),
        };
        if let Some(name) = edit.display_name {
            let trimmed = name.trim();
            if trimmed.is_empty() {
                meta.remove("displayName");
            } else {
                meta.insert("displayName".into(), json!(trimmed));
            }
        }
        if let Some(pinned) = edit.is_pinned {
            meta.insert("isPinned".into(), json!(pinned));
        }
        if let Some(status) = &edit.workspace_status {
            let definitions = self.workspace_statuses()?;
            if !definitions.iter().any(|choice| choice["id"].as_str() == Some(status)) {
                return Err(Refusal::bare(422));
            }
            meta.insert("workspaceStatus".into(), json!(status));
        }
        let pending = row["unreadPanes"].as_array().map(Vec::as_slice).unwrap_or_default();
        if let Some(unread) = edit.is_unread {
            meta.insert("isUnread".into(), json!(unread));
        }
        let mut result = public_row(row);
        if let Some(status) = meta.get("workspaceStatus").and_then(Value::as_str) {
            result["workspaceStatus"] = json!(status);
        }
        result["unread"] = json!(meta.get("isUnread") == Some(&Value::Bool(true)) || (edit.is_unread != Some(false) && !pending.is_empty()));
        result["name"] = meta
            .get("displayName")
            .filter(|v| v.as_str().is_some_and(|s| !s.is_empty()))
            .unwrap_or(&row["automaticName"])
            .clone();
        result["pinned"] = json!(meta
            .get("isPinned")
            .and_then(Value::as_bool)
            .unwrap_or(false));
        self.agent()
            .run(&Op::StateSet {
                scope: "orca".into(),
                key,
                value: Value::Object(meta),
            })
            .map_err(upstream)?;
        if edit.is_unread == Some(false) && !pending.is_empty() {
            let panes = pending.iter().map(|k| k.as_str().map(str::to_owned).ok_or_else(|| Refusal::bare(502))).collect::<Result<Vec<_>, _>>()?;
            self.agent().run(&Op::ReadPanes { panes }).map_err(upstream)?;
        }
        Ok(result)
    }
}

pub struct ListAgents<'a>(pub Option<&'a str>);

impl Message for ListAgents<'_> {
    type Output = Value;
    type Error = Refusal;
}

impl Handler<ListAgents<'_>> for Core {
    fn handle(&mut self, ListAgents(auth): ListAgents<'_>) -> Result<Value, Refusal> {
        self.read_gate("mobile.agents", auth)?;
        self.agent().run(&Op::MobileAgents).map_err(upstream)
    }
}

pub struct ReadHome<'a>(pub Option<&'a str>);

impl Message for ReadHome<'_> {
    type Output = Value;
    type Error = Refusal;
}

impl Handler<ReadHome<'_>> for Core {
    fn handle(&mut self, ReadHome(auth): ReadHome<'_>) -> Result<Value, Refusal> {
        self.read_gate("mobile.home", auth)?;
        let catalog = self.agent().run(&Op::WorktreeList { root: String::new() }).map_err(upstream)?;
        let worktrees = catalog["worktrees"].as_array().ok_or_else(|| Refusal::bare(502))?;
        Ok(json!({
            "host": { "name": self.0.env.label, "os": self.0.env.os },
            "worktreeCount": worktrees.len()
        }))
    }
}

pub struct ListWorkspaces<'a> {
    pub auth: Option<&'a str>,
    pub checkout: Option<&'a str>,
}

impl Message for ListWorkspaces<'_> {
    type Output = Value;
    type Error = Refusal;
}

impl Handler<ListWorkspaces<'_>> for Core {
    fn handle(&mut self, ListWorkspaces { auth, checkout }: ListWorkspaces<'_>) -> Result<Value, Refusal> {
        self.read_gate("mobile.workspaces", auth)?;
        let catalog = self.agent().run(&Op::MobileWorktrees).map_err(upstream)?;
        let rows = catalog["checkouts"]
            .as_array()
            .ok_or_else(|| Refusal::bare(502))?;
        let Some(id) = checkout else {
            return Ok(
                json!({"host": {"name": self.0.env.label, "os": self.0.env.os}, "repo": catalog["repo"],
                "checkouts": rows.iter().map(public_row).collect::<Vec<_>>()}),
            );
        };
        let row = rows
            .iter()
            .find(|r| r["id"] == id && r["missing"] != true)
            .ok_or_else(|| Refusal::bare(404))?;
        let workspace = row["workspace"]
            .as_str()
            .ok_or_else(|| Refusal::bare(502))?;
        let listed = self.agent().run(&Op::ThreadList).map_err(upstream)?;
        let threads = listed["threads"]
            .as_array()
            .ok_or_else(|| Refusal::bare(502))?;
        self.engine().reader_sessions(row, threads).map_err(|error| upstream(AgentError::Failed(error)))?;
        let sessions = self.engine().read(|state| {
            threads
                .iter()
                .filter(|t| t["workspace"] == workspace)
                .filter_map(|t| {
                    let id = t["id"].as_str()?;
                    let shell = state.threads.get(id)?;
                    if is_archived(shell)
                        || state.deleted.contains_key(id)
                        || shell
                            .get("worktreePath")
                            .and_then(Value::as_str)
                            .is_some_and(|path| row["path"] != path)
                    {
                        return None;
                    }
                    let title = if t["reader"].is_object() { &t["title"] } else { shell.get("title")? };
                    Some(json!({"id":id, "title":title}))
                })
                .collect::<Vec<_>>()
        });
        let active = self
            .agent()
            .run(&Op::StateGet {
                scope: "orca".into(),
                key: format!("tabs.active.{workspace}"),
            })
            .map_err(upstream)?;
        let selected = sessions
            .iter()
            .find(|t| t["id"] == active["value"])
            .map(|t| &t["id"]);
        Ok(json!({"active": selected, "sessions": sessions}))
    }
}

impl Core {
    fn workspace_statuses(&self) -> Result<Vec<Value>, Refusal> {
        let state = self.agent().run(&Op::StateGet { scope: "orca".into(), key: "ui".into() }).map_err(upstream)?;
        let ui = &state["value"];
        if !ui.is_null() && !ui.is_object() { return Err(Refusal::bare(502)); }
        let definitions = &ui["workspaceStatuses"];
        if definitions.is_null() || definitions.as_array().is_some_and(Vec::is_empty) {
            return Ok([("todo", "Todo"), ("in-progress", "In progress"), ("in-review", "In review"), ("completed", "Done")]
                .into_iter().map(|(id, label)| json!({"id": id, "label": label})).collect());
        }
        let mut statuses = Vec::new();
        for entry in definitions.as_array().ok_or_else(|| Refusal::bare(502))? {
            let id = entry["id"].as_str().filter(|s| !s.is_empty()).ok_or_else(|| Refusal::bare(502))?;
            let label = entry["label"].as_str().filter(|s| !s.is_empty()).ok_or_else(|| Refusal::bare(502))?;
            statuses.push(json!({"id":id,"label":label}));
        }
        Ok(statuses)
    }

    // A reader deep link can precede the first checkout listing on a freshly paired device.
    pub(crate) fn discover_reader_thread(&self, id: &str) -> Result<(), Refusal> {
        if self.engine().thread_exists(id) || !self.agent().configured() {
            return Ok(());
        }
        let listed = self.agent().run(&Op::ThreadList).map_err(upstream)?;
        let Some(thread) = listed["threads"].as_array().and_then(|rows| {
            rows.iter().find(|row| row["id"] == id && row["reader"].is_object() && row["workspace"].is_string())
        }) else {
            return Ok(());
        };
        let catalog = self.agent().run(&Op::MobileWorktrees).map_err(upstream)?;
        if let Some(checkout) = catalog["checkouts"].as_array().and_then(|rows| {
            rows.iter().find(|row| row["workspace"] == thread["workspace"] && row["missing"] != true && row["main"] == true)
        }) {
            self.engine().reader_sessions(checkout, std::slice::from_ref(thread))
                .map_err(|error| upstream(AgentError::Failed(error)))?;
        }
        Ok(())
    }
}
