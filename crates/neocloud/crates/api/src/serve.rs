//! The apps themselves: `/apps/<app>[@rev]/…`, `<app>.<domain>` and `<revision>.<app>.<domain>`, and how a request
//! reaches an app's VM (or one of its static files) and its answer comes back.

use crate::{
    RuntimeState,
    errors::{ApiError, error},
};
use axum::{
    body::{Body, Bytes, to_bytes},
    extract::{Path, State},
    http::{HeaderMap, HeaderValue, Method, StatusCode, Uri},
    response::{IntoResponse, Redirect, Response},
};
use neocloud_domain::bundle::{MAX_BUNDLE_BYTES, valid_app};
use neocloud_runtime::{Loaded, Runtime};
use neocloud_sandbox::{CallError, HttpRequest};
use std::sync::Arc;

/// A request to an app, as far as the app sees it.
pub struct Incoming {
    pub path: String,
    pub query: String,
    pub headers: HeaderMap,
    pub body: Bytes,
    pub method: Method,
}

/// `<app>` or `<app>@<revision>` (a preview).
fn split_preview(segment: &str) -> (&str, Option<&str>) {
    match segment.split_once('@') {
        Some((app, revision)) => (app, Some(revision)),
        None => (segment, None),
    }
}

pub async fn resolve(runtime: &Runtime, app: &str, revision: Option<&str>) -> Result<Arc<Loaded>, ApiError> {
    if !valid_app(app) || revision.is_some_and(|r| !r.chars().all(|c| c.is_ascii_hexdigit())) {
        return Err(ApiError::not_found("no such app"));
    }
    let loaded = match revision {
        Some(revision) => runtime.preview(app, revision).await,
        None => runtime.get(app).await,
    };
    match loaded {
        Ok(Some(loaded)) => Ok(loaded),
        Ok(None) => Err(ApiError::not_found("the app has no such deployment")),
        Err(e) => Err(ApiError::new(StatusCode::BAD_GATEWAY, e)),
    }
}

pub async fn app_root(
    State(runtime): RuntimeState,
    Path(app): Path<String>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Body,
) -> Response {
    serve(&runtime, &app, "/".to_owned(), &uri, headers, body, method).await
}

pub async fn app_path(
    State(runtime): RuntimeState,
    Path((app, rest)): Path<(String, String)>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Body,
) -> Response {
    serve(&runtime, &app, format!("/{rest}"), &uri, headers, body, method).await
}

/// `<app>.<domain>`, or `<revision>.<app>.<domain>` for a preview, routes the whole path to the app.
pub async fn host_routed(
    State(runtime): RuntimeState,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Body,
) -> Response {
    let host = headers
        .get("host")
        .and_then(|h| h.to_str().ok())
        .unwrap_or_default()
        .split(':')
        .next()
        .unwrap_or_default()
        .to_lowercase();
    let suffix = format!(".{}", runtime.settings().app_domain);
    let Some(label) = host.strip_suffix(&suffix) else {
        if uri.path() == "/" {
            return Redirect::temporary("/console/").into_response();
        }
        return error(StatusCode::NOT_FOUND, "use /apps/<app>/, <app>.<domain> or /console/");
    };
    let segment = match label.split_once('.') {
        Some((revision, app)) => format!("{app}@{revision}"),
        None => label.to_owned(),
    };
    serve(&runtime, &segment, uri.path().to_owned(), &uri, headers, body, method).await
}

async fn serve(
    runtime: &Arc<Runtime>,
    segment: &str,
    path: String,
    uri: &Uri,
    headers: HeaderMap,
    body: Body,
    method: Method,
) -> Response {
    let (app, revision) = split_preview(segment);
    let loaded = match resolve(runtime, app, revision).await {
        Ok(loaded) => loaded,
        Err(e) => return e.into_response(),
    };
    let Ok(bytes) = to_bytes(body, MAX_BUNDLE_BYTES).await else {
        return error(StatusCode::PAYLOAD_TOO_LARGE, "request body exceeds 8 MiB");
    };
    let request =
        Incoming { path, query: uri.query().unwrap_or_default().to_owned(), headers, body: bytes, method };
    respond(runtime, &loaded, request).await
}

/// A bundle's static file, or else the app's own handler; either way stamped with this node and the revision.
#[tracing::instrument(target = "neoc_perf", level = "trace", name = "app.request", skip_all,
    fields(app = %loaded.app, revision = %loaded.revision,
           vm.turn_wait_us = tracing::field::Empty, vm.contended_turns = tracing::field::Empty,
           http.response.status_code = tracing::field::Empty, otel.status_code = tracing::field::Empty))]
pub async fn respond(runtime: &Runtime, loaded: &Loaded, request: Incoming) -> Response {
    let node = runtime.settings().node.clone();
    let stamp = |mut response: Response| {
        let span = tracing::Span::current();
        span.record("http.response.status_code", response.status().as_u16());
        if response.status().is_server_error() {
            span.record("otel.status_code", "ERROR");
        }
        let headers = response.headers_mut();
        if let Ok(value) = HeaderValue::from_str(&node) {
            headers.insert("x-neocloud-node", value);
        }
        if let Ok(value) = HeaderValue::from_str(&loaded.revision) {
            headers.insert("x-neocloud-revision", value);
        }
        response
    };
    let Incoming { path, query, headers, body, method } = request;
    if (method == Method::GET || method == Method::HEAD)
        && let Some((kind, content)) = loaded.bundle.asset(&path)
    {
        let body = if method == Method::HEAD { String::new() } else { content.to_owned() };
        return stamp(([("content-type", kind)], body).into_response());
    }
    if (method == Method::GET || method == Method::HEAD)
        && let Some((kind, content)) = loaded.carried.as_ref().and_then(|carried| carried.binary_asset(&path))
    {
        let body = if method == Method::HEAD { Body::empty() } else { Body::from(content.to_vec()) };
        return stamp(([("content-type", kind)], body).into_response());
    }
    let request = HttpRequest { method: method.to_string(), path, query, headers, body };
    match loaded.http_vm().handle(request, &node).await {
        Ok(response) => {
            let mut builder = Response::builder().status(response.status);
            for (name, value) in response.headers {
                builder = builder.header(name, value);
            }
            stamp(
                builder
                    .body(Body::from(response.body))
                    .unwrap_or_else(|e| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, e).into_response()),
            )
        }
        Err(CallError::NoHandler(kind)) => {
            stamp(error(StatusCode::NOT_IMPLEMENTED, format!("the app registered no {kind} handler")))
        }
        Err(CallError::Script(message)) => stamp(error(StatusCode::INTERNAL_SERVER_ERROR, message)),
    }
}
