//! REST handlers for an app's data: secrets, KV, SQL, logs and queues.

use crate::{RuntimeState, errors::ApiError, ops};
use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::HashMap;

type Reply = Result<Json<Value>, ApiError>;

pub async fn secret_names(State(runtime): RuntimeState, Path(app): Path<String>) -> Reply {
    Ok(Json(json!({ "secrets": ops::secret_names(&runtime, &app).await? })))
}

#[derive(Deserialize)]
pub struct SecretBody {
    value: String,
}

pub async fn set_secret(
    State(runtime): RuntimeState,
    Path((app, name)): Path<(String, String)>,
    Json(body): Json<SecretBody>,
) -> Reply {
    ops::set_secret(&runtime, &app, &name, &body.value).await?;
    Ok(Json(json!({ "name": name })))
}

pub async fn delete_secret(
    State(runtime): RuntimeState,
    Path((app, name)): Path<(String, String)>,
) -> Result<StatusCode, ApiError> {
    if ops::delete_secret(&runtime, &app, &name).await? {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(ApiError::not_found("no such secret"))
    }
}

/// The app's KV entries: its default namespace, or one of its named ones with `?namespace=`.
pub async fn kv_list(
    State(runtime): RuntimeState,
    Path(app): Path<String>,
    Query(query): Query<HashMap<String, String>>,
) -> Reply {
    let prefix = query.get("prefix").map_or("", String::as_str);
    let entries = ops::kv_list(&runtime, &app, query.get("namespace").map(String::as_str), prefix).await?;
    Ok(Json(json!({ "entries": entries })))
}

/// Delete one key from the app's default namespace, or one of its named ones with `?namespace=`.
pub async fn kv_delete(
    State(runtime): RuntimeState,
    Path((app, key)): Path<(String, String)>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<StatusCode, ApiError> {
    if ops::kv_delete(&runtime, &app, query.get("namespace").map(String::as_str), &key).await? {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(ApiError::not_found("no such key"))
    }
}

/// Run SQL in the app's own schema, as the app's role: the console's query runner.
pub async fn sql(
    State(runtime): RuntimeState,
    Path(app): Path<String>,
    Json(body): Json<ops::SqlBody>,
) -> Reply {
    Ok(Json(ops::sql(&runtime, &app, body).await?))
}

pub async fn logs(
    State(runtime): RuntimeState,
    Path(app): Path<String>,
    Query(query): Query<HashMap<String, String>>,
) -> Reply {
    let after = query.get("after").and_then(|v| v.parse().ok()).unwrap_or(0);
    let limit = query.get("limit").and_then(|v| v.parse().ok()).unwrap_or(200);
    let lines = ops::logs(&runtime, &app, after, query.get("level").map(String::as_str), limit).await?;
    Ok(Json(json!({ "lines": lines })))
}

pub async fn queues(State(runtime): RuntimeState, Path(app): Path<String>) -> Reply {
    Ok(Json(ops::queue_status(&runtime, &app).await?))
}

#[derive(Deserialize)]
pub struct MessageBody {
    body: Value,
    #[serde(default)]
    delay: Option<f64>,
}

pub async fn send_message(
    State(runtime): RuntimeState,
    Path((app, queue)): Path<(String, String)>,
    Json(body): Json<MessageBody>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let id = ops::send_message(&runtime, &app, &queue, body.body, body.delay.unwrap_or(0.0)).await?;
    Ok((StatusCode::ACCEPTED, Json(json!({ "id": id }))))
}

pub async fn redrive(State(runtime): RuntimeState, Path(app): Path<String>) -> Reply {
    Ok(Json(json!({ "redriven": ops::redrive(&runtime, &app).await? })))
}
