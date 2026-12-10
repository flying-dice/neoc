//! One error for the control API: a status and a message. REST answers it as `{ "error": message }`, MCP shows the
//! message as the tool's error, and the services' own errors map to a status here and nowhere else.

use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use neocloud_runtime::DeployError;
use neocloud_source::CatalogError;
use serde_json::json;
use std::fmt;

#[derive(Debug)]
pub struct ApiError {
    pub status: StatusCode,
    pub message: String,
}

impl ApiError {
    pub fn new(status: StatusCode, message: impl fmt::Display) -> Self {
        Self { status, message: message.to_string() }
    }

    pub fn bad_request(message: impl fmt::Display) -> Self {
        Self::new(StatusCode::BAD_REQUEST, message)
    }

    pub fn not_found(message: impl fmt::Display) -> Self {
        Self::new(StatusCode::NOT_FOUND, message)
    }

    /// A platform failure, with the whole cause chain.
    pub fn internal(error: &anyhow::Error) -> Self {
        Self::new(StatusCode::INTERNAL_SERVER_ERROR, format!("{error:#}"))
    }
}

impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl From<anyhow::Error> for ApiError {
    fn from(error: anyhow::Error) -> Self {
        Self::internal(&error)
    }
}

/// A refused deploy is the caller's to fix (400); a failed one is the platform's (500).
impl From<DeployError> for ApiError {
    fn from(error: DeployError) -> Self {
        match error {
            DeployError::NotFound(message) => Self::not_found(message),
            DeployError::Conflict(message) => Self::new(StatusCode::CONFLICT, message),
            DeployError::Invalid(message) => Self::bad_request(message),
            DeployError::Internal(e) => Self::internal(&e),
        }
    }
}

/// Not in the catalog is 404, a request that can't be done as given is 400, a platform failure 500.
impl From<CatalogError> for ApiError {
    fn from(error: CatalogError) -> Self {
        match error {
            CatalogError::NotFound(message) => Self::not_found(message),
            CatalogError::Invalid(message) => Self::bad_request(message),
            CatalogError::Failed(e) => Self::internal(&e),
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        error(self.status, self.message)
    }
}

pub fn error(status: StatusCode, message: impl fmt::Display) -> Response {
    (status, Json(json!({ "error": message.to_string() }))).into_response()
}
