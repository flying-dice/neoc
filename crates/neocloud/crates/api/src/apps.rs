//! REST handlers for apps and their deployments.

use crate::{Assets, RuntimeState, errors::ApiError, ops};
use axum::{
    Json,
    body::Bytes,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode, header::CONTENT_TYPE},
};
use neocloud_runtime::DeployBody;
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;

type Reply = Result<Json<Value>, ApiError>;

pub async fn list_apps(State(runtime): RuntimeState) -> Reply {
    Ok(Json(json!({ "apps": ops::active_revisions(&runtime).await? })))
}

/// Every app with what its active revision holds, for the console's project cards.
pub async fn projects(State(runtime): RuntimeState) -> Reply {
    Ok(Json(json!({ "projects": ops::projects(&runtime).await? })))
}

pub async fn templates(State(assets): State<Arc<dyn Assets>>) -> Json<Value> {
    Json(json!({ "templates": assets.template_names() }))
}

#[derive(Deserialize)]
pub struct InitBody {
    template: String,
}

/// Create an app from a template bundled in the binary (the console's "New project").
pub async fn init_from_template(
    State(runtime): RuntimeState,
    State(assets): State<Arc<dyn Assets>>,
    Path(app): Path<String>,
    Json(body): Json<InitBody>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    Ok((
        StatusCode::CREATED,
        Json(ops::init_from_template(&runtime, assets.as_ref(), &app, &body.template).await?),
    ))
}

/// How a deploy sent as a package (not JSON) says what a JSON body says inside it.
#[derive(Deserialize)]
pub struct PackageQuery {
    pub label: Option<String>,
    #[serde(default)]
    pub grant_declared: bool,
    pub granted_by: Option<String>,
    /// For an `.app.ntar`: modules to grant with the deploy, separated by commas.
    pub grant: Option<String>,
    /// `ntar` says the body is an `.app.ntar` (it is also recognised by its content or its content type).
    pub format: Option<String>,
}

/// `POST /api/apps/<app>/deployments`: a JSON deployment (`files`, `apis`, ...), or a package as the body: a `.zip`, a
/// `.tar.gz` or a bundle file (any other content type), with `?label=`, `?grant_declared=true` and `?granted_by=`; a
/// package's files that aren't text are left out and listed as `skipped`. A sealed `.app.ntar` (content type
/// `application/vnd.neoc.app+ntar`, `?format=ntar`, or recognised by its `ntar.json`) is admitted whole: `?grant=a,b`.
pub async fn deploy(
    State(runtime): RuntimeState,
    Path(app): Path<String>,
    Query(query): Query<PackageQuery>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let json =
        headers.get(CONTENT_TYPE).and_then(|v| v.to_str().ok()).is_some_and(|kind| kind.contains("json"));
    let kind = headers.get(CONTENT_TYPE).and_then(|v| v.to_str().ok()).unwrap_or_default();
    if !json
        && (kind.contains("ntar")
            || query.format.as_deref() == Some("ntar")
            || neocloud_domain::ntar::is_app_ntar(&body))
    {
        return Ok((
            StatusCode::CREATED,
            Json(ops::deploy_ntar(&runtime, &app, body.to_vec(), &query).await?),
        ));
    }
    let (body, skipped) = if json {
        (
            serde_json::from_slice::<DeployBody>(&body).map_err(|e| {
                ApiError::new(StatusCode::UNPROCESSABLE_ENTITY, format!("the deployment: {e}"))
            })?,
            Vec::new(),
        )
    } else {
        ops::package_deployment(&body, &query)?
    };
    let mut deployed = ops::deploy(&runtime, &app, body).await?;
    if !skipped.is_empty() {
        deployed["skipped"] = json!(skipped); // files that aren't text can't be deployed: say which were left out
    }
    Ok((StatusCode::CREATED, Json(deployed)))
}

pub async fn deployments(State(runtime): RuntimeState, Path(app): Path<String>) -> Reply {
    Ok(Json(json!({ "revisions": ops::revisions(&runtime, &app).await? })))
}

/// One revision's bundle (files, vars, crons, queues), for the console's code view.
pub async fn revision(State(runtime): RuntimeState, Path((app, revision)): Path<(String, String)>) -> Reply {
    Ok(Json(json!({
        "revision": revision,
        "bundle": ops::bundle(&runtime, &app, &revision).await?,
        "artifact": ops::artifact(&runtime, &app, &revision).await?,
    })))
}

#[derive(Deserialize)]
pub struct RollbackBody {
    revision: String,
    /// Grant the modules the revision needs and roll back, instead of holding it.
    #[serde(default)]
    accept: bool,
    #[serde(default)]
    by: Option<String>,
}

pub async fn rollback(
    State(runtime): RuntimeState,
    Path(app): Path<String>,
    Json(body): Json<RollbackBody>,
) -> Reply {
    Ok(Json(ops::rollback(&runtime, &app, &body.revision, body.accept, body.by.as_deref()).await?))
}

pub async fn invoke(
    State(runtime): RuntimeState,
    Path(app): Path<String>,
    Json(body): Json<ops::InvokeBody>,
) -> Reply {
    Ok(Json(ops::invoke_app(&runtime, &app, body).await?))
}

#[derive(Deserialize)]
pub struct DeleteQuery {
    #[serde(default)]
    force: bool,
}

/// `DELETE /api/apps/<app>[?force=true]`: remove the app and everything it owns.
pub async fn delete_app(
    State(runtime): RuntimeState,
    Path(app): Path<String>,
    Query(query): Query<DeleteQuery>,
) -> Reply {
    Ok(Json(ops::delete_app(&runtime, &app, query.force).await?))
}
