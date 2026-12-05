//! Health, the platform's description, and the cluster's nodes.

use crate::{ApiSettings, RuntimeState, errors::ApiError, ops};
use axum::{Json, extract::State, http::StatusCode};
use serde_json::{Value, json};
use std::sync::Arc;

/// Outside the API token: a health check can't send it.
pub async fn health(State(runtime): RuntimeState) -> Result<Json<Value>, ApiError> {
    runtime
        .store()
        .ping()
        .await
        .map_err(|e| ApiError::new(StatusCode::SERVICE_UNAVAILABLE, format!("postgres: {e}")))?;
    Ok(Json(json!({ "ok": true, "node": runtime.settings().node })))
}

/// What this platform offers: ports and their adapters, modules, limits.
pub async fn platform(State(runtime): RuntimeState, State(api): State<Arc<ApiSettings>>) -> Json<Value> {
    Json(ops::platform(&runtime, &api).await)
}

pub async fn cluster(State(runtime): RuntimeState) -> Result<Json<Value>, ApiError> {
    Ok(Json(json!({ "served_by": runtime.settings().node, "nodes": ops::nodes(&runtime).await? })))
}
