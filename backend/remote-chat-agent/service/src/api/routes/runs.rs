//! `POST /runs`: one shot of the agent in a caller-named directory, or in a staging directory holding the `files` of the request. The same `X-Bot-Secret` gate as `/api/worktree`, failing
//! closed when no secret is configured, since a run writes into the working directory it is given.

use super::{respond, Call};
use crate::api::auth::{authorised_strict, channel_authorised, unauthorized};
use rca_service_core::domain::schema::{parse, Cli, NonEmpty};
use rca_service_core::application::ports::models::Freshness;
use rca_service_core::application::ports::runs::{self, RunsPort};
use rca_service_log as log;
use axum::response::Response;
use serde::Deserialize;
use serde_json::{json, Map, Value};

/// A file of a run that names no cwd.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AttachedFile {
    path: NonEmpty,
    /// Text; a binary file (a screenshot) comes as `contentBase64` instead.
    content: Option<String>,
    #[serde(rename = "contentBase64")]
    content_base64: Option<String>,
}

fn staged(file: AttachedFile) -> Result<runs::AttachedFile, String> {
    use base64::Engine;
    let path: String = file.path.into();
    let content = match (file.content, file.content_base64) {
        (Some(text), None) => text.into_bytes(),
        (None, Some(encoded)) => base64::engine::general_purpose::STANDARD.decode(encoded).map_err(|e| format!("file {path:?}: contentBase64 is not base64: {e}"))?,
        _ => return Err(format!("file {path:?} takes exactly one of content and contentBase64")),
    };
    Ok(runs::AttachedFile { path, content })
}

/// `RunRequestSchema`.
#[derive(Deserialize)]
struct RunRequest {
    prompt: NonEmpty,
    cwd: Option<NonEmpty>,
    files: Option<Vec<AttachedFile>>,
    shape: Option<NonEmpty>,
    models: Option<Vec<NonEmpty>>,
    cli: Option<Cli>,
    caller: Option<NonEmpty>,
    session: Option<NonEmpty>,
    agent: Option<NonEmpty>,
    variant: Option<NonEmpty>,
    title: Option<String>,
    auto: Option<bool>,
    /// Staged paths the prompt carries as file parts, as `opencode run -f`.
    attach: Option<Vec<NonEmpty>>,
    command: Option<NonEmpty>,
}

fn read(body: Option<&Value>) -> Result<RunRequest, String> {
    let body = body.unwrap_or(&Value::Null);
    parse::<Map<String, Value>>(body)?;
    parse(body)
}

pub async fn post(Call { app, req, body }: Call) -> Response {
    if !authorised_strict(&app, &req) {
        return unauthorized();
    }
    let asked = match read(body.as_ref()) {
        Ok(asked) => asked,
        Err(message) => return respond(400, &json!({ "error": message, "code": "INVALID_REQUEST" })),
    };
    let files = match asked.files.unwrap_or_default().into_iter().map(staged).collect::<Result<Vec<_>, _>>() {
        Ok(files) => files,
        Err(message) => return respond(400, &json!({ "error": message, "code": "INVALID_REQUEST" })),
    };
    let request = runs::Request {
        prompt: asked.prompt.into(),
        cwd: asked.cwd.map(String::from),
        files,
        shape: asked.shape.map(String::from),
        models: asked.models.unwrap_or_default().into_iter().map(String::from).collect(),
        cli: asked.cli.map(|cli| cli.as_str().to_string()),
        caller: asked.caller.map(String::from),
        session: asked.session.map(String::from),
        agent: asked.agent.map(String::from),
        variant: asked.variant.map(String::from),
        title: asked.title.filter(|t| !t.is_empty()),
        auto: asked.auto.unwrap_or(false),
        attach: asked.attach.unwrap_or_default().into_iter().map(String::from).collect(),
        command: asked.command.map(String::from),
    };
    let cwd = request.cwd.clone().unwrap_or_default();
    match app.runs.ask(request).await {
        Ok(result) => respond(200, &result),
        Err(runs::Refused::Invalid(why)) => respond(400, &json!({ "error": why, "code": "INVALID_REQUEST" })),
        Err(runs::Refused::Ledger(why)) => {
            log::error!("runs.ledger_unavailable", cwd = cwd, why = why);
            respond(503, &json!({ "error": why, "code": "LEDGER_UNAVAILABLE" }))
        }
        Err(runs::Refused::Stopped(why)) => {
            log::error!("runs.failed", cwd = cwd, why = why);
            internal()
        }
    }
}

fn internal() -> Response {
    respond(500, &json!({ "error": "Internal error", "code": "INTERNAL_ERROR" }))
}

/// `DELETE /runs/sessions?caller=<name>`: drops every kept session directory that caller made and answers how many.
pub async fn purge(Call { app, req, .. }: Call) -> Response {
    if !authorised_strict(&app, &req) {
        return unauthorized();
    }
    let Some(caller) = req.query_param("caller").filter(|c| !c.is_empty()) else {
        return respond(400, &json!({ "error": "caller is required", "code": "INVALID_REQUEST" }));
    };
    match app.runs.purge(caller).await {
        Ok(dropped) => respond(200, &json!({ "dropped": dropped })),
        Err(_) => internal(),
    }
}

/// `GET /runs/log[?limit=n]`: the run log as text, for `wf rca ask --stats` and `--savings`.
pub async fn log(Call { app, req, .. }: Call) -> Response {
    if !authorised_strict(&app, &req) {
        return unauthorized();
    }
    let limit = req.query_param("limit").and_then(|n| n.parse::<usize>().ok());
    respond(200, &json!({ "log": app.runs.log(limit) }))
}

/// `GET /runs/models[?refresh=1]`: the model table: every model of every subscription, the ladders built from them and the sources that did
/// not answer. `refresh` asks the sources now; without it the answer is of today.
pub async fn models(Call { app, req, .. }: Call) -> Response {
    if !authorised_strict(&app, &req) {
        return unauthorized();
    }
    let freshness = if req.query_param("refresh").is_some_and(|asked| asked == "1") { Freshness::Now } else { Freshness::Today };
    match app.runs.models(freshness).await {
        Ok(models) => respond(200, &json!(*models)),
        Err(why) => {
            log::error!("models.failed", why = why);
            internal()
        }
    }
}

/// `GET /runs/list[?agent=a][&q=text]`: the newest one-shot runs for the app's runs list, newest first. The service secret as `X-Bot-Secret` or as `Authorization: Bearer`.
pub async fn list(Call { app, req, .. }: Call) -> Response {
    if !channel_authorised(&app, &req) {
        return unauthorized();
    }
    let (agent, q) = (req.query_param("agent").filter(|a| !a.is_empty()), req.query_param("q").filter(|q| !q.is_empty()));
    respond(200, &json!({ "runs": app.runs.list(agent, q) }))
}

/// `GET /runs/detail/<runId>`: one run with the lines of its turn, as the app's run screen parses them.
pub async fn detail(Call { app, req, .. }: Call) -> Response {
    if !channel_authorised(&app, &req) {
        return unauthorized();
    }
    let Some(id) = req.path.rsplit('/').next().filter(|id| !id.is_empty()) else {
        return respond(400, &json!({ "error": "run id is required", "code": "INVALID_REQUEST" }));
    };
    match app.runs.detail(id.to_string()) {
        Some(run) => respond(200, &run),
        None => respond(404, &json!({ "error": "unknown run", "code": "NOT_FOUND" })),
    }
}

/// `POST /runs/cooldowns/clear` with `{ "pool": ... }`: warms a pool again in the shared ledger.
pub async fn clear_cooldown(Call { app, req, body }: Call) -> Response {
    if !authorised_strict(&app, &req) {
        return unauthorized();
    }
    let Some(pool) = body.as_ref().and_then(|b| b["pool"].as_str()).filter(|p| !p.is_empty()).map(str::to_string) else {
        return respond(400, &json!({ "error": "pool is required", "code": "INVALID_REQUEST" }));
    };
    match app.runs.clear_cooldown(pool.clone()).await {
        Ok(was_cold) => respond(200, &json!({ "pool": pool, "wasCold": was_cold })),
        Err(runs::Refused::Stopped(_)) => internal(),
        Err(runs::Refused::Invalid(why) | runs::Refused::Ledger(why)) => respond(503, &json!({ "error": why, "code": "LEDGER_UNAVAILABLE" })),
    }
}
