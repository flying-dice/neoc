//! Health, the platform's description, and the cluster's nodes.

use crate::{ApiSettings, RuntimeState, errors::ApiError, ops};
use axum::{Json, extract::State, http::StatusCode};
use neocloud_domain::bundle::MAX_BUNDLE_BYTES;
use neocloud_ports::AdapterRegistry;
use neocloud_sandbox::{OFFERED, modules::PLATFORM};
use serde_json::{Value, json};
use std::sync::Arc;

/// Outside the API token: a health check can't send it.
pub async fn health(State(runtime): RuntimeState) -> Result<Json<Value>, ApiError> {
    runtime.store().ping().await.map_err(|e| ApiError::new(StatusCode::SERVICE_UNAVAILABLE, format!("postgres: {e}")))?;
    Ok(Json(json!({ "ok": true, "node": runtime.settings().node })))
}

/// What this platform offers: ports and their adapters, modules, limits.
pub async fn platform(State(runtime): RuntimeState, State(api): State<Arc<ApiSettings>>) -> Json<Value> {
    let cfg = runtime.settings();
    let mut adapters = runtime.platform().adapters.clone();
    if let Ok(Some(running)) = runtime.store().running(&cfg.node).await
        && let Some(telemetry) = running.get("telemetry").cloned()
    {
        adapters["telemetry"] = telemetry;
    }
    Json(json!({
        "node": cfg.node,
        "adapters": adapters,
        "modules": { "platform": PLATFORM, "library": OFFERED, "native": runtime.platform().native.names() },
        "limits": {
            "call_budget_ms": cfg.call_budget.as_millis(),
            "vm_memory_mb": cfg.vm_memory_bytes / 1024 / 1024,
            "pool_size": cfg.pool_size,
            "idle_evict_secs": cfg.idle_evict.as_secs(),
            "bundle_bytes": MAX_BUNDLE_BYTES,
        },
        "security": {
            "api_token": api.token.is_some(),
            "secrets_encrypted": api.secrets_encrypted,
        },
    }))
}

pub async fn cluster(State(runtime): RuntimeState) -> Result<Json<Value>, ApiError> {
    Ok(Json(json!({ "served_by": runtime.settings().node, "nodes": ops::nodes(&runtime).await? })))
}
