//! REST handlers for the telemetry adapters (uploaded Luau scripts).

use crate::{RuntimeState, errors::ApiError, ops};
use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use serde_json::{Value, json};

pub async fn install(
    State(runtime): RuntimeState,
    Json(body): Json<ops::InstallAdapter>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    Ok((StatusCode::CREATED, Json(ops::install_adapter(&runtime, body).await?)))
}

pub async fn list(State(runtime): RuntimeState) -> Result<Json<Value>, ApiError> {
    Ok(Json(json!({ "adapters": ops::list_adapters(&runtime).await? })))
}

pub async fn toggle(
    State(runtime): RuntimeState,
    Path((name, action)): Path<(String, String)>,
) -> Result<Json<Value>, ApiError> {
    let active = match action.as_str() {
        "activate" => true,
        "deactivate" => false,
        _ => return Err(ApiError::not_found("use activate or deactivate")),
    };
    Ok(Json(ops::set_adapter_active(&runtime, &name, active).await?))
}

pub async fn remove(State(runtime): RuntimeState, Path(name): Path<String>) -> Result<StatusCode, ApiError> {
    ops::remove_adapter(&runtime, &name).await?;
    Ok(StatusCode::NO_CONTENT)
}
