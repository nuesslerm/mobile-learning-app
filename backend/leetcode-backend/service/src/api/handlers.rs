use super::auth::Admin;
use super::error::ApiError;
use super::AppState;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use leetcode_backend_core::application::code::{FormatCode, RunCode};
use leetcode_backend_core::application::judge::{PollResult, SubmitSolution, TestSolution};
use leetcode_backend_core::application::login::{ShowLoginCapture, StartLoginCapture};
use leetcode_backend_core::application::session::{CheckSession, SaveSession};
use leetcode_backend_core::domain::login_window::CaptureStart;
use leetcode_backend_core::domain::requests::{FormatRequest, RunRequest, SubmitRequest, TestRequest};
use serde_json::{json, Value};

type Reply = Result<Json<Value>, ApiError>;

pub async fn health(State(state): State<AppState>) -> Json<Value> {
    Json(json!({ "status": "ok", "commit": &*state.commit }))
}

pub async fn user_status(State(state): State<AppState>) -> Reply {
    Ok(Json(state.check_session.run(CheckSession).await?))
}

pub async fn login_session(State(state): State<AppState>) -> Json<Value> {
    let Ok(until) = state.show_login.run(ShowLoginCapture).await;
    Json(json!({ "active": until.is_some(), "expiresAt": until }))
}

pub async fn start_login(_admin: Admin, State(state): State<AppState>) -> Response {
    let Ok(CaptureStart { started, expires_at }) = state.start_login.run(StartLoginCapture).await;
    if started {
        Json(json!({ "started": true, "expiresAt": expires_at })).into_response()
    } else {
        (StatusCode::CONFLICT, Json(json!({ "error": "capture_already_active", "expiresAt": expires_at }))).into_response()
    }
}

pub async fn test(State(state): State<AppState>, Json(request): Json<TestRequest>) -> Reply {
    Ok(Json(state.test.run(TestSolution { request }).await?))
}

pub async fn submit(State(state): State<AppState>, Json(request): Json<SubmitRequest>) -> Reply {
    Ok(Json(state.submit.run(SubmitSolution { request }).await?))
}

pub async fn poll(State(state): State<AppState>, Path(id): Path<String>) -> Reply {
    Ok(Json(state.poll.run(PollResult { id }).await?))
}

pub async fn run(State(state): State<AppState>, Json(request): Json<RunRequest>) -> Reply {
    Ok(Json(state.run_code.run(RunCode { request }).await?))
}

pub async fn format(State(state): State<AppState>, Json(request): Json<FormatRequest>) -> Reply {
    Ok(Json(state.format_code.run(FormatCode { request }).await?))
}

pub async fn set_session(_admin: Admin, State(state): State<AppState>, Json(message): Json<SaveSession>) -> Reply {
    state.save_session.run(message).await?;
    Ok(Json(json!({ "ok": true })))
}

/// A path under `/api/leetcode` that no route has: refused for a caller without the admin secret before it is told 404, so the
/// admin surface is not probed.
pub async fn admin_then_not_found(_admin: Admin) -> ApiError {
    ApiError::NotFound
}
