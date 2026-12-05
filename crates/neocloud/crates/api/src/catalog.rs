//! REST handlers for the release catalog: an app's source, its releases, and the webhook that triggers a fetch.

use crate::{errors::ApiError, ops};
use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use neocloud_source::{Catalog, catalog::AddBody};
use serde_json::{Value, json};
use std::sync::Arc;

type CatalogState = State<Arc<Catalog>>;
type Reply = Result<Json<Value>, ApiError>;

/// `POST /api/webhooks/<app>/<token>`: the app's webhook. It only starts a fetch (see `Catalog::trigger`) and answers
/// at once.
pub async fn webhook(
    State(catalog): CatalogState,
    Path((app, token)): Path<(String, String)>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    catalog.trigger(&app, &token).await?;
    Ok((StatusCode::ACCEPTED, Json(json!({ "fetching": app }))))
}

/// The release hosts this node can install apps from.
pub async fn source_kinds(State(catalog): CatalogState) -> Json<Value> {
    let kinds: Vec<Value> =
        catalog.providers().all().map(|port| json!({ "kind": port.kind(), "title": port.title() })).collect();
    Json(json!({ "kinds": kinds, "polling_secs": catalog.polling().map(|d| d.as_secs()) }))
}

pub async fn source_view(State(catalog): CatalogState, Path(app): Path<String>) -> Reply {
    Ok(Json(ops::source_view(&catalog, &app).await?))
}

pub async fn source_add(
    State(catalog): CatalogState,
    Path(app): Path<String>,
    Json(body): Json<AddBody>,
) -> Reply {
    Ok(Json(ops::source_add(&catalog, &app, body).await?))
}

pub async fn source_remove(
    State(catalog): CatalogState,
    Path(app): Path<String>,
) -> Result<StatusCode, ApiError> {
    ops::source_remove(&catalog, &app).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn source_sync(State(catalog): CatalogState, Path(app): Path<String>) -> Reply {
    Ok(Json(ops::source_sync(&catalog, &app).await?))
}

/// `deploy` makes a release live; `preview` stores it as a preview revision; `accept` grants the modules the release
/// declares and makes it live. A release that declares modules the app isn't granted is held, not deployed: 202 with
/// `needs_approval` and `extra`.
pub async fn release_action(
    State(catalog): CatalogState,
    Path((app, tag, action)): Path<(String, String, String)>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let done = match action.as_str() {
        "deploy" => ops::deploy_release(&catalog, &app, &tag, true).await?,
        "preview" => ops::deploy_release(&catalog, &app, &tag, false).await?,
        "accept" => ops::accept_release(&catalog, &app, &tag, "install").await?,
        _ => return Err(ApiError::not_found("use deploy, preview or accept")),
    };
    let status = if done["needs_approval"] == true { StatusCode::ACCEPTED } else { StatusCode::CREATED };
    Ok((status, Json(done)))
}
