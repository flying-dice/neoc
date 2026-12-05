//! The bearer token that guards the control API and MCP.

use crate::{ApiSettings, errors::ApiError};
use axum::{
    extract::{Request, State},
    http::StatusCode,
    middleware::Next,
    response::{IntoResponse, Response},
};
use neocloud_domain::token::token_eq;
use std::sync::Arc;

/// `NEOCLOUD_API_TOKEN`, when set, guards the control API and MCP.
pub async fn authenticate(
    State(settings): State<Arc<ApiSettings>>,
    request: Request,
    next: Next,
) -> Response {
    if let Some(token) = &settings.token {
        let presented = request
            .headers()
            .get("authorization")
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.strip_prefix("Bearer "));
        if !presented.is_some_and(|presented| token_eq(presented, token)) {
            return ApiError::new(
                StatusCode::UNAUTHORIZED,
                "a bearer token is required (NEOCLOUD_API_TOKEN)",
            )
            .into_response();
        }
    }
    next.run(request).await
}
