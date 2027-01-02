use agent_api_agent::requests::Decision;
use serde_json::{json, Value};

#[derive(Debug, PartialEq)]
pub enum Operation<'a> {
    Workspace {
        id: &'a str,
        project: &'a str,
        name: &'a str,
        branch: &'a str,
        base: Option<&'a str>,
        path: &'a str,
    },
    Chat {
        id: &'a str,
        workspace: &'a str,
        driver: &'a str,
        model: Option<&'a str>,
    },
    RenameChat {
        chat: &'a str,
        title: &'a str,
    },
    Steer {
        rpc_id: Option<i64>,
        chat: String,
        user_message: String,
        prompt: String,
    },
    QuestionReply {
        id: i64,
        answers: Option<Vec<String>>,
    },
    ApprovalReply {
        id: i64,
        decision: Decision,
        plan: bool,
    },
    Cancel {
        chat: String,
        turn: Option<String>,
    },
    Rollback {
        chat: String,
        session: String,
        count: usize,
        rpc_id: i64,
        invoke_id: i64,
    },
    ContextUsage {
        chat: String,
        rpc_id: i64,
    },
    History {
        chat: &'a str,
        limit: usize,
        offset: usize,
    },
    Turn {
        chat: String,
        workspace: String,
        turn: String,
        user_message: String,
        driver: String,
        prompt: String,
        attachment_paths: Vec<String>,
        model: Option<String>,
        config: Option<Value>,
    },
    Native,
}

/// What the desktop is answered: its own request goes on to its server, or the answer replaces it.
#[derive(Debug, PartialEq)]
pub enum Mapped {
    Forward,
    Reply(Value),
    SidecarReply(i64, Value),
    Turn { thread: String, rca_turn: String },
}

const WORKSPACE_INSERT: &str = "INSERT INTO workspaces (local_id, id, project_id, directory_name, workspace_name, active_session_id, branch, placeholder_branch_name, state, derived_status, initialization_parent_branch, intended_target_branch, hosting_server_url, workspace_path, archive_commit, sandbox_provider, creator_user_id, organization_id, permission_level, restricted, access_level, remote_file_sync_enabled, creator_client_id, workspace_template_id, is_computer_admin, last_activity_at, created_at, updated_at) VALUES (";
const CHAT_INSERT: &str = "INSERT INTO sessions (id, workspace_id, status, claude_session_id, last_user_message_at, last_message_at, agent_type, model, acp_config, permission_mode, codex_thinking_level, agent_personality, fast_mode, claude_effort_level, feed_offset, created_at, updated_at)";
const CHAT_SELECT: &str = " SELECT ?, ?, 'idle', NULL, NULL, NULL, ?, ?, ?, ?, ?, ?, ?, ?, -1, ?, ? WHERE ? OR EXISTS (SELECT 1 FROM workspaces WHERE local_id = ?)";
const HISTORY_SELECT: &str = "SELECT id, sdk_message_id, last_assistant_message_id, session_id, role, content, created_at, turn_id, sent_at, full_message, cancelled_at, model, is_resumable_message, queue_order, sender_id, sender_session_id, sender_api_key_name, sender_source, rowid AS transcript_rowid FROM session_messages WHERE session_id = ? AND sent_at IS NOT NULL ORDER BY sent_at, rowid LIMIT ? OFFSET ?";

const RENAME_CHAT: &str = "UPDATE sessions SET title = ? WHERE id = ?";

pub fn native_sql_shapes() -> [(&'static str, String); 5] {
    let parameters = |columns: &str| vec!["?"; columns.matches(',').count() + 1].join(", ");
    [
        ("workspace-create", format!("{WORKSPACE_INSERT}{})", parameters(WORKSPACE_INSERT))),
        ("chat-create", format!("{CHAT_INSERT} VALUES ({})", parameters(CHAT_INSERT))),
        ("chat-create-if-workspace", format!("{CHAT_INSERT}{CHAT_SELECT}")),
        ("chat-rename", RENAME_CHAT.into()),
        ("chat-history", HISTORY_SELECT.into()),
    ]
}

pub fn classify(invoke: &Value) -> Result<Operation<'_>, &'static str> {
    if invoke["type"] != "invoke" || !invoke["id"].is_i64() {
        return Err("Expected a Conductor invoke envelope");
    }
    let args = &invoke["args"];
    match invoke["cmd"].as_str() {
        Some("rpc_to_sidecar") => sidecar(args, invoke["id"].as_i64().ok_or("Missing invoke id")?),
        Some("plugin:sql|execute" | "plugin:sql|select") if args["db"] == "sqlite:conductor.db" => {
            let query = required(&args["query"])?;
            let query = query.split_whitespace().collect::<Vec<_>>().join(" ");
            let values = &args["values"];
            match invoke["cmd"].as_str() {
                Some("plugin:sql|execute") if query.starts_with(WORKSPACE_INSERT) => {
                    Ok(Operation::Workspace {
                        id: required(&values[0])?,
                        project: required(&values[2])?,
                        name: required(&values[3])?,
                        branch: required(&values[6])?,
                        base: if values[7].is_null() && values[10].is_null() {
                            None
                        } else {
                            Some(required(&values[11])?)
                        },
                        path: required(&values[13])?,
                    })
                }
                Some("plugin:sql|execute")
                    if query.strip_prefix(CHAT_INSERT) == Some(CHAT_SELECT) =>
                {
                    chat(values, 2)
                }
                Some("plugin:sql|execute")
                    if query
                        .strip_prefix(CHAT_INSERT)
                        .is_some_and(|tail| tail.starts_with(" VALUES (")) =>
                {
                    chat(values, 6)
                }
                Some("plugin:sql|execute") if query == RENAME_CHAT => {
                    Ok(Operation::RenameChat {
                        chat: required(&values[1])?,
                        title: required(&values[0])?,
                    })
                }
                Some("plugin:sql|select") if query == HISTORY_SELECT => Ok(Operation::History {
                    chat: required(&values[0])?,
                    limit: index(&values[1])?,
                    offset: index(&values[2])?,
                }),
                _ if unsupported_lifecycle(&query) => {
                    Err("Unsupported Conductor workspace or chat lifecycle operation")
                }
                _ => Ok(Operation::Native),
            }
        }
        Some(_) => Ok(Operation::Native),
        None => Err("Expected a Conductor command"),
    }
}

fn chat(values: &Value, driver_index: usize) -> Result<Operation<'_>, &'static str> {
    Ok(Operation::Chat {
        id: required(&values[0])?,
        workspace: required(&values[1])?,
        driver: required(&values[driver_index])?,
        model: values[driver_index + 1].as_str(),
    })
}

fn unsupported_lifecycle(query: &str) -> bool {
    let words = query
        .split_whitespace()
        .take(4)
        .map(str::to_ascii_lowercase)
        .collect::<Vec<_>>();
    matches!(words.as_slice(), [verb, from, table, ..] if verb == "delete" && from == "from" && matches!(table.as_str(), "workspaces" | "sessions"))
        || matches!(words.as_slice(), [verb, table, set, column] if verb == "update" && set == "set"
            && matches!(table.as_str(), "sessions" | "workspaces") && matches!(column.trim_end_matches('='), "archived_at" | "archived" | "deleted_at"))
}

fn sidecar(args: &Value, invoke_id: i64) -> Result<Operation<'static>, &'static str> {
    let line = required(&args["line"])?;
    let rpc: Value = serde_json::from_str(line).map_err(|_| "Invalid Conductor sidecar JSON")?;
    if let Some(id) = rpc["id"].as_i64().filter(|id| *id < 0 && rpc.get("method").is_none()) {
        if rpc["jsonrpc"] != "2.0" {
            return Err("Invalid Conductor approval reply");
        }
        let result = &rpc["result"];
        if let Some(approved) = result["approved"].as_bool() {
            return Ok(Operation::ApprovalReply { id, decision: if approved { Decision::Accept } else { Decision::Decline }, plan: true });
        }
        if let Some(cancelled) = result["cancelled"].as_bool() {
            let answers = if cancelled {
                None
            } else {
                Some(serde_json::from_value::<Vec<String>>(result["answers"].clone())
                    .map_err(|_| "Invalid Conductor question answers")?)
            };
            return Ok(Operation::QuestionReply { id, answers });
        }
        let decision = match result["decision"].as_str() {
            Some("allow") => Decision::Accept,
            Some("deny") => Decision::Decline,
            Some("allow_edits_for_session") => Decision::AcceptEditsForSession,
            _ => return Err("Unsupported Conductor approval decision"),
        };
        return Ok(Operation::ApprovalReply { id, decision, plan: false });
    }
    if rpc["method"] == "steer" {
        let params = &rpc["params"];
        if rpc["jsonrpc"] != "2.0" || params["type"] != "query" {
            return Err("Invalid Conductor steer");
        }
        return Ok(Operation::Steer {
            rpc_id: rpc["id"].as_i64(),
            chat: required(&params["id"])?.into(),
            user_message: required(&params["options"]["userMessageId"])?.into(),
            prompt: required(&params["prompt"])?.into(),
        });
    }
    if rpc["method"] == "cancel" {
        let params = &rpc["params"];
        if rpc["jsonrpc"] != "2.0" || params["type"] != "cancel" {
            return Err("Invalid Conductor cancel");
        }
        let turn = match &params["turnId"] {
            Value::Null => None,
            id => Some(required(id)?.into()),
        };
        return Ok(Operation::Cancel {
            chat: required(&params["id"])?.into(),
            turn,
        });
    }
    if rpc["method"] == "codexRollback" {
        let params = &rpc["params"];
        if rpc["jsonrpc"] != "2.0" || params["type"] != "codex_rollback" || params["agentType"] != "codex" {
            return Err("Invalid Conductor Codex rollback");
        }
        let count = index(&params["numTurns"]).ok().filter(|count| *count > 0)
            .ok_or("Invalid Conductor rollback turn count")?;
        return Ok(Operation::Rollback {
            chat: required(&params["id"])?.into(),
            session: required(&params["threadId"])?.into(),
            rpc_id: rpc["id"].as_i64().ok_or("Missing Conductor rollback RPC id")?,
            count,
            invoke_id,
        });
    }
    if rpc["method"] == "contextUsage" && rpc["params"]["agentType"] == "codex" {
        let params = &rpc["params"];
        if rpc["jsonrpc"] != "2.0" || params["type"] != "context_usage" {
            return Err("Invalid Conductor Codex usage request");
        }
        return Ok(Operation::ContextUsage {
            chat: required(&params["id"])?.into(),
            rpc_id: rpc["id"].as_i64().ok_or("Missing Conductor usage RPC id")?,
        });
    }
    if rpc["method"] != "query" {
        return Ok(Operation::Native);
    }
    let params = &rpc["params"];
    if rpc["jsonrpc"] != "2.0" || params["type"] != "query" {
        return Err("Invalid Conductor turn query");
    }
    let options = &params["options"];
    let attachment_paths = match &options["localMessageEnrichment"]["attachmentPaths"] {
        Value::Null => Vec::new(),
        Value::Array(paths) => paths.iter()
            .map(|path| {
                let path = required(path)?;
                let relative = path.strip_prefix('/').unwrap_or(path);
                if path.contains('\\') || path.chars().any(char::is_control)
                    || relative.split('/').any(|part| matches!(part, "" | "." | ".."))
                {
                    return Err("Invalid workspace attachment path");
                }
                Ok(path.to_owned())
            })
            .collect::<Result<Vec<_>, _>>()?,
        _ => return Err("Expected workspace attachment paths"),
    };
    let agent = required(&params["agentType"])?;
    let driver = match agent {
        "claude" => "claudeAgent",
        other => other,
    };
    Ok(Operation::Turn {
        chat: required(&params["id"])?.to_owned(),
        workspace: required(&options["workspaceId"])?.to_owned(),
        turn: required(&options["turnId"])?.to_owned(),
        user_message: required(&options["userMessageId"])?.to_owned(),
        driver: driver.to_owned(),
        prompt: required(&params["prompt"])?.to_owned(),
        attachment_paths,
        model: options["model"].as_str().map(str::to_owned),
        config: match agent {
            "codex" => Some(codex_config(options)),
            "claude" => Some(claude_config(options)),
            _ => None,
        },
    })
}

fn claude_config(options: &Value) -> Value {
    let agent = &options["agentParams"];
    json!({
        "provider": "claude",
        "requiresToolApprovals": options["requiresToolApprovals"].as_bool().unwrap_or(false),
        "collaborationMode": options["permissionMode"].as_str().unwrap_or("default"),
        "model": options["model"].as_str(),
        "thinkingLevel": agent["effortLevel"].as_str(),
        "fastMode": options["fastMode"].as_bool().or_else(|| agent["fastMode"].as_bool()).unwrap_or(false)
    })
}

fn codex_config(options: &Value) -> Value {
    let agent = &options["agentParams"];
    let flag = |name: &str, default| options[name].as_bool().unwrap_or(default);
    json!({
        "collaborationMode": options["permissionMode"].as_str().or_else(|| options["collaborationMode"].as_str()).unwrap_or("default"),
        "model": options["model"].as_str(),
        "thinkingLevel": agent["modelReasoningEffort"].as_str(),
        "personality": agent["personality"].as_str(),
        "fastMode": options["fastMode"].as_bool().or_else(|| agent["fastMode"].as_bool()).unwrap_or(false),
        "ultrafast": agent["ultrafast"].as_bool().unwrap_or(false),
        "requiresToolApprovals": flag("requiresToolApprovals", false),
        "autoPermissionModeEnabled": flag("autoPermissionModeEnabled", false),
        "additionalDirectories": options["additionalDirectories"].as_array().map(Vec::as_slice).unwrap_or_default(),
        "chromeEnabled": flag("chromeEnabled", false),
        "localExecutionMcpEnabled": flag("localExecutionMcpEnabled", false),
        "getDiffCommentsEnabled": flag("getDiffCommentsEnabled", true),
        "localControlToolsEnabled": flag("localControlToolsEnabled", true),
        "localArtifactsEnabled": flag("localArtifactsEnabled", true),
        "previewSurfaceToolsEnabled": flag("previewSurfaceToolsEnabled", false)
    })
}

fn required(value: &Value) -> Result<&str, &'static str> {
    value
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .ok_or("Missing required Conductor field")
}

fn index(value: &Value) -> Result<usize, &'static str> {
    value
        .as_u64()
        .and_then(|n| usize::try_from(n).ok())
        .ok_or("Invalid Conductor history pagination")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sql(query: &str, values: Value) -> Value {
        json!({ "type": "invoke", "id": 1, "cmd": "plugin:sql|execute", "args": { "db": "sqlite:conductor.db", "query": query, "values": values } })
    }

    #[test]
    fn given_something_that_is_not_an_invoke_envelope_when_classified_then_it_is_refused() {
        assert_eq!(classify(&json!({ "type": "other", "id": 1 })), Err("Expected a Conductor invoke envelope"));
        assert_eq!(classify(&json!({ "type": "invoke", "id": "x" })), Err("Expected a Conductor invoke envelope"));
        assert_eq!(classify(&json!({ "type": "invoke", "id": 1 })), Err("Expected a Conductor command"));
    }

    #[test]
    fn given_a_command_the_mapper_does_not_own_when_classified_then_it_is_native() {
        assert_eq!(classify(&json!({ "type": "invoke", "id": 1, "cmd": "get_window_state" })), Ok(Operation::Native));
        assert_eq!(classify(&sql("SELECT 1", json!([]))), Ok(Operation::Native));
    }

    #[test]
    fn given_the_rename_statement_when_classified_then_the_chat_and_title_come_from_its_values_in_order() {
        let invoke = sql("UPDATE   sessions SET title = ? WHERE id = ?", json!(["New title", "chat-1"]));
        assert_eq!(classify(&invoke), Ok(Operation::RenameChat { chat: "chat-1", title: "New title" }));
    }

    #[test]
    fn given_a_delete_or_archive_of_a_workspace_or_chat_when_classified_then_the_lifecycle_is_refused_whatever_the_case() {
        for query in ["delete from Workspaces where id = ?", "DELETE FROM sessions WHERE id = ?", "UPDATE sessions SET archived_at = ? WHERE id = ?"] {
            assert_eq!(classify(&sql(query, json!(["x"]))), Err("Unsupported Conductor workspace or chat lifecycle operation"), "{query}");
        }
    }

    #[test]
    fn given_a_statement_with_a_missing_value_when_classified_then_it_is_refused_not_guessed() {
        assert!(classify(&sql("UPDATE sessions SET title = ? WHERE id = ?", json!(["only one"]))).is_err());
    }
}
