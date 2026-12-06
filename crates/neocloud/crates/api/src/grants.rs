//! REST handlers for an app's module grants (zero trust: an app's VM can `require` only what is granted).

use crate::{RuntimeState, errors::ApiError, ops};
use axum::{
    Json,
    extract::{Path, Query, State},
};
use serde::Deserialize;
use serde_json::Value;
use std::collections::HashMap;

type Reply = Result<Json<Value>, ApiError>;

/// `GET /api/apps/<app>/grants`: `{ granted, declared, pending, offered }`.
pub async fn view(State(runtime): RuntimeState, Path(app): Path<String>) -> Reply {
    Ok(Json(ops::grants_view(&runtime, &app).await?))
}

#[derive(Deserialize)]
pub struct GrantsBody {
    modules: Vec<String>,
    /// Who is granting: `console` (the default), `cli`, `dev` or `mcp`.
    #[serde(default)]
    by: Option<String>,
}

/// `PUT /api/apps/<app>/grants` `{ modules }`: grant exactly these.
pub async fn replace(
    State(runtime): RuntimeState,
    Path(app): Path<String>,
    Json(body): Json<GrantsBody>,
) -> Reply {
    Ok(Json(ops::grants_set(&runtime, &app, &body.modules, true, body.by.as_deref()).await?))
}

/// `POST /api/apps/<app>/grants` `{ modules }`: grant these as well.
pub async fn add_many(
    State(runtime): RuntimeState,
    Path(app): Path<String>,
    Json(body): Json<GrantsBody>,
) -> Reply {
    Ok(Json(ops::grants_set(&runtime, &app, &body.modules, false, body.by.as_deref()).await?))
}

/// `POST /api/apps/<app>/grants/<module>` (`?by=cli`): grant one module.
pub async fn add(
    State(runtime): RuntimeState,
    Path((app, module)): Path<(String, String)>,
    Query(query): Query<HashMap<String, String>>,
) -> Reply {
    Ok(Json(ops::grants_set(&runtime, &app, &[module], false, query.get("by").map(String::as_str)).await?))
}

/// `DELETE /api/apps/<app>/grants/<module>` (`?by=cli`): take one module back.
pub async fn revoke(
    State(runtime): RuntimeState,
    Path((app, module)): Path<(String, String)>,
    Query(query): Query<HashMap<String, String>>,
) -> Reply {
    Ok(Json(ops::grants_revoke(&runtime, &app, &module, query.get("by").map(String::as_str)).await?))
}

/// `GET /api/apps/<app>/grants-history`: `{ history: [{ module, action, by, at }] }`, newest first.
pub async fn history(State(runtime): RuntimeState, Path(app): Path<String>) -> Reply {
    Ok(Json(ops::grants_history(&runtime, &app).await?))
}
