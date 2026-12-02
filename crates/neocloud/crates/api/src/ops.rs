//! The operations of the control API, once: the REST handlers and the MCP tools are thin adapters over these. Each
//! checks its own input (names are parsed here, at the edge) and answers `Ok(value)` or an [`ApiError`].

use crate::{
    Assets,
    apps::PackageQuery,
    errors::ApiError,
    serve::{resolve, respond},
};
use axum::{
    body::to_bytes,
    http::{HeaderMap, HeaderName, HeaderValue, Method, StatusCode},
};
use neocloud_domain::{
    apis,
    bundle::{AppFiles, MAX_BUNDLE_BYTES, check_app, valid_name},
};
use neocloud_ports::{AdapterRegistry, NewAdapter};
use neocloud_runtime::{DeployBody, GRANTORS, Runtime, deploy_bundle, deploy_with, missing_native, rollback_revision};
use neocloud_store::GrantChange;
use neocloud_source::{Catalog, catalog};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::{collections::HashMap, sync::Arc};

pub type Op = Result<Value, ApiError>;

const MAX_ADAPTER_SOURCE: usize = 1024 * 1024;
const MAX_QUEUE_DELAY_SECS: f64 = 86_400.0;
const MAX_INVOKE_BODY: usize = 64 * 1024;

fn json_of(value: impl Serialize) -> Op {
    serde_json::to_value(value).map_err(|e| ApiError::internal(&e.into()))
}

/// The app name every seam shows the same message for.
pub fn app_name(app: &str) -> Result<(), ApiError> {
    check_app(app).map_err(ApiError::bad_request)
}

fn name(kind: &str, value: &str) -> Result<(), ApiError> {
    if valid_name(value) { Ok(()) } else { Err(ApiError::bad_request(format!("use {kind} name of letters, digits, - and _"))) }
}

// ---- cluster and apps --------------------------------------------------------------------------------------------

pub async fn nodes(runtime: &Runtime) -> Op {
    json_of(runtime.store().nodes().await?)
}

pub async fn active_revisions(runtime: &Runtime) -> Op {
    json_of(runtime.store().active_revisions().await?)
}

pub async fn projects(runtime: &Runtime) -> Op {
    json_of(runtime.store().projects().await?)
}

pub async fn revisions(runtime: &Runtime, app: &str) -> Op {
    app_name(app)?;
    json_of(runtime.store().revisions(app).await?)
}

/// One revision's bundle (files, vars, crons, queues).
pub async fn bundle(runtime: &Runtime, app: &str, revision: &str) -> Op {
    app_name(app)?;
    json_of(runtime.store().bundle(app, revision).await?.ok_or_else(|| ApiError::not_found("no such revision"))?)
}

pub async fn deploy(runtime: &Runtime, app: &str, body: DeployBody) -> Op {
    Ok(deploy_bundle(runtime, app, body).await?)
}

/// The deployment a package (a `.zip`, a `.tar.gz` or a bundle file) is: read by `neoc-package` like every deploy.
pub fn package_deployment(bytes: &[u8], query: &PackageQuery) -> Result<DeployBody, ApiError> {
    let package = neoc_package::Package::from_bytes(bytes).map_err(ApiError::bad_request)?;
    let files = AppFiles::from_package(package).map_err(ApiError::bad_request)?;
    let mut body = DeployBody::from_settings(files.body, query.label.as_deref().unwrap_or("deploy"))
        .map_err(|e| ApiError::bad_request(format!("neocloud.json: {e}")))?;
    body.grant_declared = query.grant_declared;
    body.granted_by.clone_from(&query.granted_by);
    Ok(body)
}

/// Create an app from a template bundled in the binary.
pub async fn init_from_template(runtime: &Runtime, assets: &dyn Assets, app: &str, template: &str) -> Op {
    app_name(app)?;
    if matches!(runtime.store().active_revision(app).await, Ok(Some(_))) {
        return Err(ApiError::new(StatusCode::CONFLICT, format!("there is already an app called {app}")));
    }
    let Some(mut bundle) = assets.template_bundle(template) else {
        return Err(ApiError::not_found(format!("no template {template}")));
    };
    bundle["label"] = json!(format!("from the {template} template"));
    let body: DeployBody = serde_json::from_value(bundle).map_err(|e| ApiError::internal(&e.into()))?;
    // a template ships with the binary: the person chose it, so it gets the modules its code requires and declares
    let mut modules = apis::required_by(&body.bundle.files);
    modules.extend(body.bundle.apis.iter().cloned());
    let modules: Vec<String> = modules.into_iter().collect();
    Ok(deploy_with(runtime, app, body, &GrantChange::Add { modules: &modules, by: "console" }).await?)
}

pub async fn rollback(runtime: &Runtime, app: &str, revision: &str) -> Op {
    app_name(app)?;
    if rollback_revision(runtime, app, revision).await? {
        Ok(json!({ "app": app, "revision": revision }))
    } else {
        Err(ApiError::not_found("no such revision"))
    }
}

// ---- module grants -----------------------------------------------------------------------------------------------

/// Who is recorded as granting: `console` unless the caller says `cli` or `dev`.
fn grantor(by: Option<&str>) -> Result<&str, ApiError> {
    let by = by.unwrap_or("console");
    if GRANTORS.contains(&by) { Ok(by) } else { Err(ApiError::bad_request("use console, cli or dev for who is granting")) }
}

/// The app's grants as the console shows them: what is granted, what its live revision declares, what it declares
/// beyond the grants (`pending`), and every module on offer with its kind and a one-line summary.
pub async fn grants_view(runtime: &Runtime, app: &str) -> Op {
    app_name(app)?;
    let store = runtime.store();
    if !store.app_exists(app).await? {
        return Err(ApiError::not_found(format!("no app {app}")));
    }
    let granted = store.granted_modules(app).await?;
    let declared = match store.active_revision(app).await? {
        Some(revision) => store.bundle(app, &revision).await?.map_or_default(|bundle| bundle.apis),
        None => Vec::new(),
    };
    let pending = apis::exceeding(&declared, &granted);
    let native = runtime.platform().native.installed().map(|m| json!({ "module": m.name, "kind": "native", "summary": m.summary }));
    let offered: Vec<Value> = apis::OFFERED
        .iter()
        .map(|o| json!({ "module": o.name, "kind": apis::kind(o.name), "summary": o.summary }))
        .chain(native)
        .collect();
    Ok(json!({ "granted": granted, "declared": declared, "pending": pending, "offered": offered }))
}

/// Change the grants (`replace`: grant exactly `modules`, otherwise grant them as well), then answer the new view. Every
/// node that has the app loaded rebuilds its VMs.
pub async fn grants_set(runtime: &Runtime, app: &str, modules: &[String], replace: bool, by: Option<&str>) -> Op {
    app_name(app)?;
    let by = grantor(by)?;
    apis::check_offered(modules).map_err(ApiError::bad_request)?;
    if let Some(reason) = missing_native(runtime, modules) {
        return Err(ApiError::bad_request(reason));
    }
    if !runtime.store().app_exists(app).await? {
        return Err(ApiError::not_found(format!("no app {app}")));
    }
    let change = if replace { GrantChange::Replace { modules, by } } else { GrantChange::Add { modules, by } };
    runtime.store().change_grants(app, &change).await?;
    runtime.event(app, "-", "info", format!("{} grants: {}", if replace { "set the" } else { "added to the" }, modules.join(", ")));
    grants_view(runtime, app).await
}

/// Take a module back from the app and answer the new view; the app's VMs rebuild without it.
pub async fn grants_revoke(runtime: &Runtime, app: &str, module: &str) -> Op {
    app_name(app)?;
    if runtime.store().revoke_grant(app, module).await? {
        runtime.event(app, "-", "info", format!("revoked {module}"));
    }
    grants_view(runtime, app).await
}

// ---- secrets, KV, SQL, logs, queues ------------------------------------------------------------------------------

pub async fn secret_names(runtime: &Runtime, app: &str) -> Op {
    app_name(app)?;
    json_of(runtime.store().secret_names(app).await?)
}

pub async fn set_secret(runtime: &Runtime, app: &str, secret: &str, value: &str) -> Result<(), ApiError> {
    app_name(app)?;
    if !valid_name(secret) || value.is_empty() {
        return Err(ApiError::bad_request("use a secret name of letters, digits, - and _ and a non-empty value"));
    }
    Ok(runtime.store().set_secret(app, secret, value).await?)
}

/// Whether there was a secret to delete.
pub async fn delete_secret(runtime: &Runtime, app: &str, secret: &str) -> Result<bool, ApiError> {
    app_name(app)?;
    Ok(runtime.store().delete_secret(app, secret).await?)
}

/// The app's KV entries: its default namespace, or one of its named ones.
pub async fn kv_list(runtime: &Runtime, app: &str, namespace: Option<&str>, prefix: &str) -> Op {
    app_name(app)?;
    let scope = match namespace.filter(|n| !n.is_empty()) {
        Some(namespace) => {
            name("a namespace", namespace)?;
            format!("{app}.{namespace}")
        }
        None => app.to_owned(),
    };
    json_of(runtime.platform().kv.list(&scope, prefix, 1000).await?)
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

impl SqlBody {
    fn returns_rows(&self) -> bool {
        self.rows.unwrap_or_else(|| {
            let first = self.sql.split_whitespace().next().unwrap_or_default().to_lowercase();
            matches!(first.as_str(), "select" | "with" | "values" | "table" | "show") || self.sql.to_lowercase().contains(" returning ")
        })
    }
}

/// Run SQL in the app's own schema, as the app's role. A failing statement is the caller's (400).
pub async fn sql(runtime: &Runtime, app: &str, body: SqlBody) -> Op {
    app_name(app)?;
    let sql = &runtime.platform().sql;
    let result = if body.returns_rows() {
        sql.query(app, &body.sql, body.params).await.map(|rows| json!({ "rows": rows }))
    } else {
        sql.exec(app, &body.sql, body.params).await
    };
    result.map_err(ApiError::bad_request)
}

pub async fn logs(runtime: &Runtime, app: &str, after: i64, level: Option<&str>, limit: i64) -> Op {
    app_name(app)?;
    json_of(runtime.store().log_lines(app, after, level, limit.clamp(1, 1000)).await?)
}

/// Pending counts per queue, dead letters, and the queue adapter's name.
pub async fn queue_status(runtime: &Runtime, app: &str) -> Op {
    app_name(app)?;
    let queue = &runtime.platform().queue;
    let pending: Map<String, Value> = queue.depth(app).await?.into_iter().map(|(queue, n)| (queue, json!(n))).collect();
    Ok(json!({ "adapter": queue.name(), "pending": pending, "dead_letters": queue.dead_letters(app).await? }))
}

/// Send a message to one of the app's queues; answers its id.
pub async fn send_message(runtime: &Runtime, app: &str, queue: &str, body: Value, delay: f64) -> Op {
    app_name(app)?;
    name("a queue", queue)?;
    let delay = if delay.is_nan() { 0.0 } else { delay.clamp(0.0, MAX_QUEUE_DELAY_SECS) };
    Ok(json!(runtime.platform().queue.send(app, queue, body, delay).await?))
}

pub async fn redrive(runtime: &Runtime, app: &str) -> Op {
    app_name(app)?;
    Ok(json!(runtime.platform().queue.redrive(app).await?))
}

// ---- invoking an app ---------------------------------------------------------------------------------------------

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

/// Send a test request to an app on this node and return what it answered.
pub async fn invoke_app(runtime: &Arc<Runtime>, app: &str, invoke: InvokeBody) -> Op {
    let loaded = resolve(runtime, app, invoke.revision.as_deref()).await.map_err(|e| ApiError::new(e.status, "the app is not available"))?;
    let method = Method::from_bytes(invoke.method.to_uppercase().as_bytes()).map_err(ApiError::bad_request)?;
    let (path, query) = invoke.path.split_once('?').map_or((invoke.path.as_str(), ""), |(path, query)| (path, query));
    let mut headers = HeaderMap::new();
    for (name, value) in &invoke.headers {
        if let (Ok(name), Ok(value)) = (name.parse::<HeaderName>(), HeaderValue::from_str(value)) {
            headers.insert(name, value);
        }
    }
    let request = crate::serve::Incoming { path: path.to_owned(), query: query.to_owned(), headers, body: invoke.body.unwrap_or_default().into_bytes(), method };
    let response = respond(runtime, &loaded, request).await;
    let status = response.status().as_u16();
    let headers: Map<String, Value> = response.headers().iter().map(|(n, v)| (n.to_string(), json!(v.to_str().unwrap_or_default()))).collect();
    let bytes = to_bytes(response.into_body(), MAX_BUNDLE_BYTES).await.unwrap_or_default();
    let text = String::from_utf8_lossy(&bytes);
    let truncated = text.len() > MAX_INVOKE_BODY;
    let body = if truncated { text[..text.floor_char_boundary(MAX_INVOKE_BODY)].to_owned() } else { text.into_owned() };
    Ok(json!({ "status": status, "node": runtime.settings().node, "headers": headers, "body": body, "truncated": truncated }))
}

// ---- the catalog -------------------------------------------------------------------------------------------------

pub async fn source_view(catalog: &Catalog, app: &str) -> Op {
    catalog.view(app).await?.ok_or_else(|| ApiError::not_found(format!("{app} isn't in the catalog")))
}

pub async fn source_add(catalog: &Catalog, app: &str, body: catalog::AddBody) -> Op {
    Ok(catalog.add(app, body).await?)
}

pub async fn source_remove(catalog: &Catalog, app: &str) -> Result<(), ApiError> {
    if catalog.remove(app).await? { Ok(()) } else { Err(ApiError::not_found(format!("{app} isn't in the catalog"))) }
}

pub async fn source_sync(catalog: &Catalog, app: &str) -> Op {
    Ok(catalog.sync(app, true).await?)
}

/// Accept a synced release: grant the app exactly the modules it declares and make it live.
pub async fn accept_release(catalog: &Catalog, app: &str, tag: &str) -> Op {
    Ok(catalog.accept(app, tag).await?)
}

/// Make a synced release live, or (`live: false`) store it as a preview revision.
pub async fn deploy_release(catalog: &Catalog, app: &str, tag: &str, live: bool) -> Op {
    Ok(catalog.deploy(app, tag, live).await?)
}

// ---- adapters ----------------------------------------------------------------------------------------------------

#[derive(Deserialize)]
pub struct InstallAdapter {
    pub name: String,
    pub port: String,
    /// The adapter's Luau source: it returns `{ export_batch = function(batch) ... end }`.
    pub source: String,
    #[serde(default)]
    pub config: Value,
    /// Hosts (`name` or `name:port`) the adapter may reach.
    #[serde(default)]
    pub grants: Vec<String>,
    #[serde(default = "yes")]
    pub activate: bool,
}

fn yes() -> bool {
    true
}

pub async fn install_adapter(runtime: &Runtime, body: InstallAdapter) -> Op {
    name("an adapter", &body.name)?;
    if body.port != "telemetry" {
        return Err(ApiError::bad_request("Luau adapters are supported for the telemetry port in this version"));
    }
    if body.source.len() > MAX_ADAPTER_SOURCE {
        return Err(ApiError::bad_request("an adapter's source is limited to 1 MiB"));
    }
    let config = if body.config.is_null() { json!({}) } else { body.config };
    // load it once here so a broken adapter is refused instead of failing on every node
    runtime
        .platform()
        .adapter_validator
        .validate(&body.name, &body.source, config.clone(), body.grants.clone())
        .await
        .map_err(ApiError::bad_request)?;
    let adapter = NewAdapter { name: body.name, port: body.port, source: body.source, config, grants: body.grants, active: body.activate };
    let installed = runtime.store().install(adapter).await?;
    Ok(json!({ "name": installed.name, "port": installed.port, "sha256": installed.sha256, "active": installed.active }))
}

pub async fn list_adapters(runtime: &Runtime) -> Op {
    json_of(runtime.store().list().await?)
}

pub async fn set_adapter_active(runtime: &Runtime, adapter: &str, active: bool) -> Op {
    if runtime.store().set_active(adapter, active).await? {
        Ok(json!({ "name": adapter, "active": active }))
    } else {
        Err(ApiError::not_found("no such adapter"))
    }
}

pub async fn remove_adapter(runtime: &Runtime, adapter: &str) -> Result<(), ApiError> {
    if runtime.store().remove(adapter).await? { Ok(()) } else { Err(ApiError::not_found("no such adapter")) }
}
