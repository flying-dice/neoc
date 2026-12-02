//! One listener per node, serving the control API (`/api/*`), MCP (`/mcp`), the console (`/console`), the apps
//! (`/apps/<app>/…`, `<app>.<domain>`, and previews at `/apps/<app>@<revision>/…` or `<revision>.<app>.<domain>`) and
//! `/healthz`. Every node serves all of it, so the load balancer needs no affinity.

use crate::{
    bundle::{Bundle, valid_app, valid_name},
    logs::Logs,
    runtime::{Loaded, Runtime},
    store::ADAPTER_CHANNEL,
    vm::{CallError, OFFERED, Request},
};
use axum::{
    Json, Router,
    body::{Body, to_bytes},
    extract::{Path, Query, Request as AxumRequest, State},
    http::{HeaderMap, HeaderValue, Method, StatusCode, Uri},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{any, delete, get, post, put},
};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::Row;
use std::{collections::HashMap, sync::Arc};

type Shared = State<Arc<Runtime>>;

const MAX_BODY: usize = 8 * 1024 * 1024;

pub fn router(runtime: Arc<Runtime>) -> Router {
    let control = Router::new()
        .route("/api/platform", get(platform))
        .route("/api/cluster", get(cluster))
        .route("/api/apps", get(list_apps))
        .route("/api/projects", get(projects))
        .route("/api/templates", get(templates))
        .route("/api/apps/{app}/init", post(init_from_template))
        .route("/api/apps/{app}/deployments", post(deploy).get(deployments))
        .route("/api/apps/{app}/deployments/{revision}", get(revision))
        .route("/api/apps/{app}/rollback", post(rollback))
        .route("/api/apps/{app}/secrets", get(secret_names))
        .route("/api/apps/{app}/secrets/{name}", put(set_secret).delete(delete_secret))
        .route("/api/apps/{app}/kv", get(kv_list))
        .route("/api/apps/{app}/sql", post(sql))
        .route("/api/apps/{app}/logs", get(logs))
        .route("/api/apps/{app}/queues", get(queues))
        .route("/api/apps/{app}/queues/{queue}/messages", post(send_message))
        .route("/api/apps/{app}/dead-letters/redrive", post(redrive))
        .route("/api/apps/{app}/invoke", post(invoke))
        .route("/api/adapters", get(list_adapters).post(install_adapter))
        .route("/api/adapters/{name}", delete(remove_adapter))
        .route("/api/adapters/{name}/{action}", post(toggle_adapter))
        .route("/mcp", post(crate::mcp::handle))
        .layer(middleware::from_fn_with_state(runtime.clone(), authenticate));
    let mut router: Router<Arc<Runtime>> = Router::new()
        .merge(control)
        .route("/healthz", get(health))
        .route("/apps/{app}", any(app_root))
        .route("/apps/{app}/", any(app_root))
        .route("/apps/{app}/{*rest}", any(app_path));
    let dir = runtime.cfg.console_dir.clone();
    let console = move |uri: Uri| crate::assets::console(dir.clone(), uri);
    router = router
        .route("/console", get(|| async { axum::response::Redirect::permanent("/console/") }))
        .route("/console/", get(console.clone()))
        .route("/console/{*rest}", get(console));
    router.fallback(host_routed).with_state(runtime)
}

/// `NEOCLOUD_API_TOKEN`, when set, guards the control API and MCP.
async fn authenticate(State(runtime): Shared, request: AxumRequest, next: Next) -> Response {
    if let Some(token) = &runtime.cfg.api_token {
        let presented = request
            .headers()
            .get("authorization")
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.strip_prefix("Bearer "));
        // compare digests so the time taken says nothing about the token
        let matches = presented.is_some_and(|p| Sha256::digest(p.as_bytes()) == Sha256::digest(token.as_bytes()));
        if !matches {
            return error(StatusCode::UNAUTHORIZED, "a bearer token is required (NEOCLOUD_API_TOKEN)");
        }
    }
    next.run(request).await
}

pub fn error(status: StatusCode, message: impl std::fmt::Display) -> Response {
    (status, Json(json!({ "error": message.to_string() }))).into_response()
}

fn internal(e: impl std::fmt::Display) -> Response {
    error(StatusCode::INTERNAL_SERVER_ERROR, e)
}

#[allow(clippy::result_large_err)] // the error is the response itself
fn check_app(app: &str) -> Result<(), Response> {
    if valid_app(app) {
        Ok(())
    } else {
        Err(error(StatusCode::BAD_REQUEST, "use a lowercase app name (letters, digits, inner hyphens)"))
    }
}

async fn health(State(runtime): Shared) -> Response {
    match sqlx::query("SELECT 1").execute(&runtime.store.pool).await {
        Ok(_) => Json(json!({ "ok": true, "node": runtime.cfg.node })).into_response(),
        Err(e) => error(StatusCode::SERVICE_UNAVAILABLE, format!("postgres: {e}")),
    }
}

/// What this platform offers: ports and their adapters, modules, limits.
async fn platform(State(runtime): Shared) -> Response {
    let cfg = &runtime.cfg;
    let mut adapters = runtime.platform.adapters.clone();
    if let Ok(row) = sqlx::query("SELECT adapters FROM nodes WHERE name = $1").bind(&cfg.node).fetch_one(&runtime.store.pool).await
        && let Some(telemetry) = row.get::<Value, _>(0).get("telemetry").cloned()
    {
        adapters["telemetry"] = telemetry;
    }
    Json(json!({
        "node": cfg.node,
        "adapters": adapters,
        "modules": {
            "platform": ["neocloud:http", "neocloud:kv", "neocloud:cache", "neocloud:sql", "neocloud:queue", "neocloud:cron", "neocloud:env", "neocloud:node"],
            "library": OFFERED,
        },
        "limits": {
            "call_budget_ms": cfg.call_budget.as_millis(),
            "vm_memory_mb": cfg.vm_memory_bytes / 1024 / 1024,
            "pool_size": cfg.pool_size,
            "idle_evict_secs": cfg.idle_evict.as_secs(),
            "bundle_bytes": 8 * 1024 * 1024,
        },
        "security": {
            "api_token": cfg.api_token.is_some(),
            "secrets_encrypted": cfg.cluster_key.is_some(),
        },
    }))
    .into_response()
}

async fn cluster(State(runtime): Shared) -> Response {
    match runtime.store.nodes().await {
        Ok(nodes) => Json(json!({ "served_by": runtime.cfg.node, "nodes": nodes })).into_response(),
        Err(e) => internal(e),
    }
}

async fn list_apps(State(runtime): Shared) -> Response {
    match runtime.store.active_revisions().await {
        Ok(apps) => Json(json!({ "apps": apps })).into_response(),
        Err(e) => internal(e),
    }
}

/// Every app with what its active revision holds, for the console's project cards.
async fn projects(State(runtime): Shared) -> Response {
    match runtime.store.projects().await {
        Ok(projects) => Json(json!({ "projects": projects })).into_response(),
        Err(e) => internal(e),
    }
}

async fn templates() -> Response {
    Json(json!({ "templates": crate::assets::template_names() })).into_response()
}

#[derive(Deserialize)]
struct InitBody {
    template: String,
}

/// Create an app from a template bundled in the binary (the console's "New project").
async fn init_from_template(State(runtime): Shared, Path(app): Path<String>, Json(body): Json<InitBody>) -> Response {
    if let Err(response) = check_app(&app) {
        return response;
    }
    if matches!(runtime.store.active_revision(&app).await, Ok(Some(_))) {
        return error(StatusCode::CONFLICT, format!("there is already an app called {app}"));
    }
    let Some(mut bundle) = crate::assets::template_bundle(&body.template) else {
        return error(StatusCode::NOT_FOUND, format!("no template {}", body.template));
    };
    bundle["label"] = json!(format!("from the {} template", body.template));
    let deploy: DeployBody = match serde_json::from_value(bundle) {
        Ok(deploy) => deploy,
        Err(e) => return internal(e),
    };
    match do_deploy(&runtime, &app, deploy).await {
        Ok(result) => (StatusCode::CREATED, Json(result)).into_response(),
        Err((status, message)) => error(status, message),
    }
}

#[derive(Deserialize)]
pub struct DeployBody {
    #[serde(default)]
    pub label: Option<String>,
    #[serde(flatten)]
    pub bundle: Bundle,
}

/// Validate and store a bundle, make it active and announce it. Shared with MCP.
pub async fn do_deploy(runtime: &Runtime, app: &str, body: DeployBody) -> Result<Value, (StatusCode, String)> {
    if !valid_app(app) {
        return Err((StatusCode::BAD_REQUEST, "use a lowercase app name (letters, digits, inner hyphens)".into()));
    }
    body.bundle.validate().map_err(|m| (StatusCode::BAD_REQUEST, m))?;
    let label = body.label.unwrap_or_else(|| "deploy".to_owned());
    let revision = runtime.store.deploy(app, &label, &body.bundle).await.map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    let preview = format!("http://{revision}.{app}.{}/", runtime.cfg.app_domain);
    Ok(json!({ "app": app, "revision": revision, "label": label, "preview": preview }))
}

async fn deploy(State(runtime): Shared, Path(app): Path<String>, Json(body): Json<DeployBody>) -> Response {
    match do_deploy(&runtime, &app, body).await {
        Ok(result) => (StatusCode::CREATED, Json(result)).into_response(),
        Err((status, message)) => error(status, message),
    }
}

async fn deployments(State(runtime): Shared, Path(app): Path<String>) -> Response {
    match runtime.store.revisions(&app).await {
        Ok(revisions) => Json(json!({ "revisions": revisions })).into_response(),
        Err(e) => internal(e),
    }
}

/// One revision's bundle (files, vars, crons, queues), for the console's code view.
async fn revision(State(runtime): Shared, Path((app, revision)): Path<(String, String)>) -> Response {
    match runtime.store.bundle(&app, &revision).await {
        Ok(Some(bundle)) => Json(json!({ "revision": revision, "bundle": bundle })).into_response(),
        Ok(None) => error(StatusCode::NOT_FOUND, "no such revision"),
        Err(e) => internal(e),
    }
}

#[derive(Deserialize)]
struct RollbackBody {
    revision: String,
}

async fn rollback(State(runtime): Shared, Path(app): Path<String>, Json(body): Json<RollbackBody>) -> Response {
    match runtime.store.rollback(&app, &body.revision).await {
        Ok(true) => Json(json!({ "app": app, "revision": body.revision })).into_response(),
        Ok(false) => error(StatusCode::NOT_FOUND, "no such revision"),
        Err(e) => internal(e),
    }
}

async fn secret_names(State(runtime): Shared, Path(app): Path<String>) -> Response {
    match runtime.store.secret_names(&app).await {
        Ok(names) => Json(json!({ "secrets": names })).into_response(),
        Err(e) => internal(e),
    }
}

#[derive(Deserialize)]
struct SecretBody {
    value: String,
}

async fn set_secret(
    State(runtime): Shared,
    Path((app, name)): Path<(String, String)>,
    Json(body): Json<SecretBody>,
) -> Response {
    if !valid_name(&name) || body.value.is_empty() {
        return error(StatusCode::BAD_REQUEST, "use a secret name of letters, digits, - and _ and a non-empty value");
    }
    match runtime.store.set_secret(&app, &name, &body.value).await {
        Ok(()) => Json(json!({ "name": name })).into_response(),
        Err(e) => internal(e),
    }
}

async fn delete_secret(State(runtime): Shared, Path((app, name)): Path<(String, String)>) -> Response {
    match runtime.store.delete_secret(&app, &name).await {
        Ok(true) => StatusCode::NO_CONTENT.into_response(),
        Ok(false) => error(StatusCode::NOT_FOUND, "no such secret"),
        Err(e) => internal(e),
    }
}

async fn kv_list(State(runtime): Shared, Path(app): Path<String>, Query(query): Query<HashMap<String, String>>) -> Response {
    let prefix = query.get("prefix").cloned().unwrap_or_default();
    match runtime.platform.kv.list(&app, &prefix, 1000).await {
        Ok(entries) => Json(json!({ "entries": entries })).into_response(),
        Err(e) => internal(e),
    }
}

#[derive(Deserialize)]
pub struct SqlBody {
    pub sql: String,
    #[serde(default)]
    pub params: Vec<Value>,
    /// Return rows (a query) or `rows_affected` (a statement). Defaults to guessing from the first word.
    #[serde(default)]
    pub rows: Option<bool>,
}

pub fn returns_rows(body: &SqlBody) -> bool {
    body.rows.unwrap_or_else(|| {
        let first = body.sql.trim_start().split_whitespace().next().unwrap_or_default().to_lowercase();
        matches!(first.as_str(), "select" | "with" | "values" | "table" | "show") || body.sql.to_lowercase().contains(" returning ")
    })
}

/// Run SQL in the app's own schema, as the app's role: the console's query runner.
async fn sql(State(runtime): Shared, Path(app): Path<String>, Json(body): Json<SqlBody>) -> Response {
    if let Err(response) = check_app(&app) {
        return response;
    }
    let result = if returns_rows(&body) {
        runtime.platform.sql.query(&app, &body.sql, body.params).await.map(|rows| json!({ "rows": rows }))
    } else {
        runtime.platform.sql.exec(&app, &body.sql, body.params).await
    };
    match result {
        Ok(value) => Json(value).into_response(),
        Err(e) => error(StatusCode::BAD_REQUEST, e),
    }
}

async fn logs(State(runtime): Shared, Path(app): Path<String>, Query(query): Query<HashMap<String, String>>) -> Response {
    let after = query.get("after").and_then(|v| v.parse().ok()).unwrap_or(0);
    let limit = query.get("limit").and_then(|v| v.parse().ok()).unwrap_or(200_i64).clamp(1, 1000);
    match Logs::query(&runtime.store.pool, &app, after, query.get("level").map(String::as_str), limit).await {
        Ok(lines) => Json(json!({ "lines": lines })).into_response(),
        Err(e) => internal(e),
    }
}

async fn queues(State(runtime): Shared, Path(app): Path<String>) -> Response {
    let depth = runtime.platform.queue.depth(&app).await;
    let dead = runtime.platform.queue.dead_letters(&app).await;
    match (depth, dead) {
        (Ok(depth), Ok(dead)) => {
            let depth: serde_json::Map<String, Value> = depth.into_iter().map(|(queue, n)| (queue, json!(n))).collect();
            Json(json!({ "adapter": runtime.platform.queue.name(), "pending": depth, "dead_letters": dead })).into_response()
        }
        (Err(e), _) | (_, Err(e)) => internal(e),
    }
}

#[derive(Deserialize)]
struct MessageBody {
    body: Value,
    #[serde(default)]
    delay: Option<f64>,
}

async fn send_message(
    State(runtime): Shared,
    Path((app, queue)): Path<(String, String)>,
    Json(body): Json<MessageBody>,
) -> Response {
    if !valid_name(&queue) {
        return error(StatusCode::BAD_REQUEST, "use a queue name of letters, digits, - and _");
    }
    match runtime.platform.queue.send(&app, &queue, body.body, body.delay.unwrap_or(0.0).clamp(0.0, 86_400.0)).await {
        Ok(id) => (StatusCode::ACCEPTED, Json(json!({ "id": id }))).into_response(),
        Err(e) => internal(e),
    }
}

async fn redrive(State(runtime): Shared, Path(app): Path<String>) -> Response {
    match runtime.platform.queue.redrive(&app).await {
        Ok(moved) => Json(json!({ "redriven": moved })).into_response(),
        Err(e) => internal(e),
    }
}

#[derive(Deserialize)]
pub struct InvokeBody {
    #[serde(default = "get_method")]
    pub method: String,
    #[serde(default = "root_path")]
    pub path: String,
    #[serde(default)]
    pub body: Option<String>,
    #[serde(default)]
    pub headers: HashMap<String, String>,
    /// A preview of a specific revision instead of the active one.
    #[serde(default)]
    pub revision: Option<String>,
}

fn get_method() -> String {
    "GET".to_owned()
}
fn root_path() -> String {
    "/".to_owned()
}

/// Send a test request to an app on this node and return what it answered. Shared with MCP.
pub async fn do_invoke(runtime: &Arc<Runtime>, app: &str, invoke: InvokeBody) -> Result<Value, (StatusCode, String)> {
    let loaded = resolve(runtime, app, invoke.revision.as_deref()).await.map_err(|r| (r.status(), "the app is not available".to_owned()))?;
    let method = Method::from_bytes(invoke.method.to_uppercase().as_bytes()).map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))?;
    let (path, query) = match invoke.path.split_once('?') {
        Some((path, query)) => (path.to_owned(), query.to_owned()),
        None => (invoke.path.clone(), String::new()),
    };
    let mut headers = HeaderMap::new();
    for (name, value) in invoke.headers {
        if let (Ok(name), Ok(value)) = (name.parse::<axum::http::HeaderName>(), HeaderValue::from_str(&value)) {
            headers.insert(name, value);
        }
    }
    let response = respond(runtime, &loaded, path, query, headers, invoke.body.unwrap_or_default().into_bytes(), method).await;
    let status = response.status().as_u16();
    let headers: serde_json::Map<String, Value> =
        response.headers().iter().map(|(n, v)| (n.to_string(), json!(v.to_str().unwrap_or_default()))).collect();
    let bytes = to_bytes(response.into_body(), MAX_BODY).await.unwrap_or_default();
    let text = String::from_utf8_lossy(&bytes);
    let truncated = text.len() > 64 * 1024;
    let body = if truncated { text[..text.floor_char_boundary(64 * 1024)].to_owned() } else { text.into_owned() };
    Ok(json!({ "status": status, "node": runtime.cfg.node, "headers": headers, "body": body, "truncated": truncated }))
}

async fn invoke(State(runtime): Shared, Path(app): Path<String>, Json(body): Json<InvokeBody>) -> Response {
    match do_invoke(&runtime, &app, body).await {
        Ok(result) => Json(result).into_response(),
        Err((status, message)) => error(status, message),
    }
}

// ---- adapters ----------------------------------------------------------------------------------------------------

#[derive(Deserialize)]
struct InstallAdapter {
    name: String,
    port: String,
    /// The adapter's Luau source: it returns `{ export_batch = function(batch) ... end }`.
    source: String,
    #[serde(default)]
    config: Value,
    /// Hosts (`name` or `name:port`) the adapter may reach.
    #[serde(default)]
    grants: Vec<String>,
    #[serde(default = "yes")]
    activate: bool,
}

fn yes() -> bool {
    true
}

async fn install_adapter(State(runtime): Shared, Json(body): Json<InstallAdapter>) -> Response {
    if !valid_name(&body.name) {
        return error(StatusCode::BAD_REQUEST, "use an adapter name of letters, digits, - and _");
    }
    if body.port != "telemetry" {
        return error(StatusCode::BAD_REQUEST, "Luau adapters are supported for the telemetry port in this version");
    }
    if body.source.len() > 1024 * 1024 {
        return error(StatusCode::BAD_REQUEST, "an adapter's source is limited to 1 MiB");
    }
    let config = if body.config.is_null() { json!({}) } else { body.config };
    // load it once here so a broken adapter is refused instead of failing on every node
    if let Err(e) = crate::telemetry::LuauSink::load(&body.name, &body.source, config.clone(), body.grants.clone(), reqwest::Client::new()).await {
        return error(StatusCode::BAD_REQUEST, e);
    }
    let sha = Sha256::digest(body.source.as_bytes()).iter().fold(String::new(), |mut out, b| {
        use std::fmt::Write as _;
        let _ = write!(out, "{b:02x}");
        out
    });
    let result = sqlx::query(
        "INSERT INTO adapters (name, port, sha256, source, config, grants, active) VALUES ($1, $2, $3, $4, $5, $6, $7) \
         ON CONFLICT (name) DO UPDATE SET port = excluded.port, sha256 = excluded.sha256, source = excluded.source, \
         config = excluded.config, grants = excluded.grants, active = excluded.active, installed_at = now()",
    )
    .bind(&body.name)
    .bind(&body.port)
    .bind(&sha)
    .bind(&body.source)
    .bind(config)
    .bind(json!(body.grants))
    .bind(body.activate)
    .execute(&runtime.store.pool)
    .await;
    match result {
        Ok(_) => {
            let _ = sqlx::query("SELECT pg_notify($1, $2)").bind(ADAPTER_CHANNEL).bind(&body.name).execute(&runtime.store.pool).await;
            (StatusCode::CREATED, Json(json!({ "name": body.name, "port": body.port, "sha256": sha, "active": body.activate }))).into_response()
        }
        Err(e) => internal(e),
    }
}

async fn list_adapters(State(runtime): Shared) -> Response {
    let rows = sqlx::query(
        "SELECT name, port, sha256, config, grants, active, extract(epoch from installed_at)::float8, length(source) FROM adapters ORDER BY name",
    )
    .fetch_all(&runtime.store.pool)
    .await;
    match rows {
        Ok(rows) => {
            let adapters: Vec<Value> = rows
                .into_iter()
                .map(|row| {
                    json!({
                        "name": row.get::<String, _>(0), "port": row.get::<String, _>(1), "sha256": row.get::<String, _>(2),
                        "config": row.get::<Value, _>(3), "grants": row.get::<Value, _>(4), "active": row.get::<bool, _>(5),
                        "installed_at": row.get::<f64, _>(6), "bytes": row.get::<i32, _>(7),
                    })
                })
                .collect();
            Json(json!({ "adapters": adapters })).into_response()
        }
        Err(e) => internal(e),
    }
}

async fn toggle_adapter(State(runtime): Shared, Path((name, action)): Path<(String, String)>) -> Response {
    let active = match action.as_str() {
        "activate" => true,
        "deactivate" => false,
        _ => return error(StatusCode::NOT_FOUND, "use activate or deactivate"),
    };
    match sqlx::query("UPDATE adapters SET active = $2 WHERE name = $1").bind(&name).bind(active).execute(&runtime.store.pool).await {
        Ok(done) if done.rows_affected() == 1 => {
            let _ = sqlx::query("SELECT pg_notify($1, $2)").bind(ADAPTER_CHANNEL).bind(&name).execute(&runtime.store.pool).await;
            Json(json!({ "name": name, "active": active })).into_response()
        }
        Ok(_) => error(StatusCode::NOT_FOUND, "no such adapter"),
        Err(e) => internal(e),
    }
}

async fn remove_adapter(State(runtime): Shared, Path(name): Path<String>) -> Response {
    match sqlx::query("DELETE FROM adapters WHERE name = $1").bind(&name).execute(&runtime.store.pool).await {
        Ok(done) if done.rows_affected() == 1 => {
            let _ = sqlx::query("SELECT pg_notify($1, $2)").bind(ADAPTER_CHANNEL).bind(&name).execute(&runtime.store.pool).await;
            StatusCode::NO_CONTENT.into_response()
        }
        Ok(_) => error(StatusCode::NOT_FOUND, "no such adapter"),
        Err(e) => internal(e),
    }
}

// ---- the apps ----------------------------------------------------------------------------------------------------

/// `<app>` or `<app>@<revision>` (a preview).
fn split_preview(segment: &str) -> (&str, Option<&str>) {
    match segment.split_once('@') {
        Some((app, revision)) => (app, Some(revision)),
        None => (segment, None),
    }
}

async fn resolve(runtime: &Arc<Runtime>, app: &str, revision: Option<&str>) -> Result<Arc<Loaded>, Response> {
    if !valid_app(app) || revision.is_some_and(|r| !r.chars().all(|c| c.is_ascii_hexdigit())) {
        return Err(error(StatusCode::NOT_FOUND, "no such app"));
    }
    let loaded = match revision {
        Some(revision) => runtime.preview(app, revision).await,
        None => runtime.get(app).await,
    };
    match loaded {
        Ok(Some(loaded)) => Ok(loaded),
        Ok(None) => Err(error(StatusCode::NOT_FOUND, "the app has no such deployment")),
        Err(e) => Err(error(StatusCode::BAD_GATEWAY, e)),
    }
}

async fn app_root(State(runtime): Shared, Path(app): Path<String>, method: Method, uri: Uri, headers: HeaderMap, body: Body) -> Response {
    serve(&runtime, &app, "/".to_owned(), &uri, headers, body, method).await
}

async fn app_path(
    State(runtime): Shared,
    Path((app, rest)): Path<(String, String)>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Body,
) -> Response {
    serve(&runtime, &app, format!("/{rest}"), &uri, headers, body, method).await
}

/// `<app>.<domain>`, or `<revision>.<app>.<domain>` for a preview, routes the whole path to the app.
async fn host_routed(State(runtime): Shared, method: Method, uri: Uri, headers: HeaderMap, body: Body) -> Response {
    let host = headers
        .get("host")
        .and_then(|h| h.to_str().ok())
        .unwrap_or_default()
        .split(':')
        .next()
        .unwrap_or_default()
        .to_lowercase();
    let suffix = format!(".{}", runtime.cfg.app_domain);
    let Some(label) = host.strip_suffix(&suffix) else {
        if uri.path() == "/" {
            return axum::response::Redirect::temporary("/console/").into_response();
        }
        return error(StatusCode::NOT_FOUND, "use /apps/<app>/, <app>.<domain> or /console/");
    };
    let segment = match label.split_once('.') {
        Some((revision, app)) => format!("{app}@{revision}"),
        None => label.to_owned(),
    };
    serve(&runtime, &segment, uri.path().to_owned(), &uri, headers, body, method).await
}

async fn serve(runtime: &Arc<Runtime>, segment: &str, path: String, uri: &Uri, headers: HeaderMap, body: Body, method: Method) -> Response {
    let (app, revision) = split_preview(segment);
    let loaded = match resolve(runtime, app, revision).await {
        Ok(loaded) => loaded,
        Err(response) => return response,
    };
    let Ok(bytes) = to_bytes(body, MAX_BODY).await else {
        return error(StatusCode::PAYLOAD_TOO_LARGE, "request body exceeds 8 MiB");
    };
    respond(runtime, &loaded, path, uri.query().unwrap_or_default().to_owned(), headers, bytes.to_vec(), method).await
}

async fn respond(
    runtime: &Arc<Runtime>,
    loaded: &Loaded,
    path: String,
    query: String,
    headers: HeaderMap,
    body: Vec<u8>,
    method: Method,
) -> Response {
    let node = runtime.cfg.node.clone();
    let stamp = |mut response: Response| {
        let headers = response.headers_mut();
        if let Ok(value) = HeaderValue::from_str(&node) {
            headers.insert("x-neocloud-node", value);
        }
        if let Ok(value) = HeaderValue::from_str(&loaded.revision) {
            headers.insert("x-neocloud-revision", value);
        }
        response
    };
    if (method == Method::GET || method == Method::HEAD)
        && let Some((kind, content)) = loaded.bundle.asset(&path)
    {
        let body = if method == Method::HEAD { String::new() } else { content.to_owned() };
        return stamp(([("content-type", kind)], body).into_response());
    }
    let request = Request {
        method: method.to_string(),
        path,
        query,
        headers: headers
            .iter()
            .filter_map(|(name, value)| value.to_str().ok().map(|v| (name.as_str().to_owned(), v.to_owned())))
            .collect(),
        body,
    };
    match loaded.vm().handle(request, &node).await {
        Ok(response) => {
            let mut builder = Response::builder().status(response.status);
            for (name, value) in response.headers {
                builder = builder.header(name, value);
            }
            stamp(builder.body(Body::from(response.body)).unwrap_or_else(internal))
        }
        Err(CallError::NoHandler(kind)) => stamp(error(StatusCode::NOT_IMPLEMENTED, format!("the app registered no {kind} handler"))),
        Err(CallError::Script(message)) => stamp(error(StatusCode::INTERNAL_SERVER_ERROR, message)),
    }
}
