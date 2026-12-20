//! The operations of the control API, once: the REST handlers and the MCP tools are thin adapters over these. Each
//! checks its own input (names are parsed here, at the edge) and answers `Ok(value)` or an [`ApiError`].

use crate::{
    ApiSettings, Assets,
    apps::PackageQuery,
    errors::ApiError,
    serve::{resolve, respond},
};
use axum::{
    body::to_bytes,
    http::{HeaderMap, HeaderName, HeaderValue, Method, StatusCode},
};
use neoc_package::ntar::Target;
use neocloud_domain::{
    apis,
    bundle::{AppFiles, MAX_BUNDLE_BYTES, check_app, valid_name},
};
use neocloud_ports::{AdapterRegistry, NewAdapter};
use neocloud_runtime::{
    DeployBody, NtarDeploy, Rollback, Runtime, deploy_bundle, deploy_ntar as deploy_app_ntar, deploy_with,
    native_refusal, rollback_revision,
};
use neocloud_sandbox::modules::PLATFORM;
use neocloud_source::{Catalog, catalog};
use neocloud_store::GrantChange;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::{collections::HashMap, sync::Arc};

pub type Op = Result<Value, ApiError>;

const MAX_ADAPTER_SOURCE: usize = 1024 * 1024;
const MAX_QUEUE_DELAY_SECS: f64 = 86_400.0;
/// How long after a deletion the app's late log lines are removed: a writer's batch window is 250 ms.
const LOG_FLUSH_GRACE: std::time::Duration = std::time::Duration::from_secs(1);
const MAX_INVOKE_BODY: usize = 64 * 1024;

fn json_of(value: impl Serialize) -> Op {
    serde_json::to_value(value).map_err(|e| ApiError::internal(&e.into()))
}

/// The app name every seam shows the same message for.
pub fn app_name(app: &str) -> Result<(), ApiError> {
    check_app(app).map_err(ApiError::bad_request)
}

fn name(kind: &str, value: &str) -> Result<(), ApiError> {
    if valid_name(value) {
        Ok(())
    } else {
        Err(ApiError::bad_request(format!("use {kind} name of letters, digits, - and _")))
    }
}

// ---- cluster and apps --------------------------------------------------------------------------------------------

/// What this platform offers: ports and their adapters, modules, limits, and what the API requires.
pub async fn platform(runtime: &Runtime, api: &ApiSettings) -> Value {
    let cfg = runtime.settings();
    let mut adapters = runtime.platform().adapters.clone();
    if let Ok(Some(running)) = runtime.store().running(&cfg.node).await
        && let Some(telemetry) = running.get("telemetry").cloned()
    {
        adapters["telemetry"] = telemetry;
    }
    let library: Vec<&str> = apis::OFFERED
        .iter()
        .map(|offered| offered.name)
        .filter(|name| apis::kind(name) != "platform")
        .collect();
    json!({
        "node": cfg.node,
        "namespaces": cfg.namespace_listen,
        "package_uploads": true,
        "target": Target::current().map(Target::as_str),
        "adapters": adapters,
        "modules": { "platform": PLATFORM, "library": library, "native": runtime.platform().native.names() },
        "limits": {
            "call_budget_ms": cfg.call_budget.as_millis(),
            "vm_memory_mb": cfg.vm_memory_bytes / 1024 / 1024,
            "pool_size": cfg.pool_size,
            "idle_evict_secs": cfg.idle_evict.as_secs(),
            "bundle_bytes": MAX_BUNDLE_BYTES,
        },
        "security": { "api_token": api.token.is_some(), "secrets_encrypted": api.secrets_encrypted },
    })
}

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
    json_of(
        runtime
            .store()
            .bundle(app, revision)
            .await?
            .ok_or_else(|| ApiError::not_found("no such revision"))?,
    )
}

/// The persisted `.app.ntar` of a revision (`digest`, `size`), or `null` for a revision that did not come from one.
pub async fn artifact(runtime: &Runtime, app: &str, revision: &str) -> Op {
    app_name(app)?;
    Ok(runtime
        .store()
        .artifact_info(app, revision)
        .await?
        .map_or(Value::Null, |(digest, size)| json!({ "digest": digest, "size": size })))
}

pub async fn deploy(runtime: &Runtime, app: &str, body: DeployBody) -> Op {
    Ok(json!(deploy_bundle(runtime, app, body).await?))
}

/// The deployment a package (a `.zip`, a `.tar.gz` or a bundle file) is: read by `neoc-package` like every deploy, with the
/// paths it left out because they aren't text.
pub fn package_deployment(bytes: &[u8], query: &PackageQuery) -> Result<(DeployBody, Vec<String>), ApiError> {
    let package = neoc_package::Package::from_bytes(bytes).map_err(ApiError::bad_request)?;
    let files = AppFiles::from_package(package).map_err(ApiError::bad_request)?;
    let mut body = DeployBody::from_settings(files.body, query.label.as_deref().unwrap_or("deploy"))
        .map_err(|e| ApiError::bad_request(format!("neocloud.json: {e}")))?;
    body.grant_declared = query.grant_declared;
    body.granted_by.clone_from(&query.granted_by);
    Ok((body, files.skipped))
}

/// Deploy an `.app.ntar` (compressed or not) as the body: admitted before any of the app runs, stored with its archive and made
/// live. `?grant=` names modules to grant with it (offered ones, and native libraries the archive carries), separated by
/// commas; `?grant_declared=true` grants everything the archive declares.
pub async fn deploy_ntar(runtime: &Runtime, app: &str, bytes: Vec<u8>, query: &PackageQuery) -> Op {
    let grant = query.grant.as_deref().map_or_default(|list| {
        list.split(',').map(str::trim).filter(|name| !name.is_empty()).map(str::to_owned).collect()
    });
    let options = NtarDeploy {
        label: query.label.clone(),
        target: neocloud_store::ArtifactTarget::CreateOrUpdate,
        grant,
        grant_declared: query.grant_declared,
        granted_by: query.granted_by.clone(),
    };
    Ok(json!(deploy_app_ntar(runtime, app, bytes, options).await?))
}

/// Delete an app and its resources on every node. Refuse deletion when it would break exact references, unless forced.
pub async fn delete_app(runtime: &Runtime, app: &str, force: bool) -> Op {
    app_name(app)?;
    let store = runtime.store();
    if !store.app_exists(app).await? {
        return Err(ApiError::not_found(format!("no app {app}")));
    }
    let references = neocloud_store::references_to(store, app).await?;
    if !references.is_empty() && !force {
        return Err(ApiError::new(
            StatusCode::CONFLICT,
            format!(
                "{app} can't be deleted while other apps reference what it shares ({}). Remove the exact references or delete with force",
                references.join("; ")
            ),
        ));
    }
    store.delete_app(app).await?;
    let platform = runtime.platform();
    platform.cache.purge(app).await?;
    platform.sql.forget(app);
    store.announce(app).await?;
    // a log writer batches for a moment, so lines the app wrote just before it went can land after the deletion
    let (store, app_name) = (store.clone(), app.to_owned());
    tokio::spawn(async move {
        tokio::time::sleep(LOG_FLUSH_GRACE).await;
        if let Err(error) = store.purge_orphan_logs(&app_name).await {
            tracing::warn!(app = %app_name, %error, "could not remove the last log lines of a deleted app");
        }
    });
    Ok(json!({ "app": app, "deleted": true, "unbound": references }))
}

/// Create an app from a template bundled in the binary.
pub async fn init_from_template(runtime: &Runtime, assets: &dyn Assets, app: &str, template: &str) -> Op {
    app_name(app)?;
    if matches!(runtime.store().active_revision(app).await, Ok(Some(_))) {
        return Err(ApiError::new(StatusCode::CONFLICT, format!("there is already an app called {app}")));
    }
    let Some(settings) = assets.template_bundle(template) else {
        return Err(ApiError::not_found(format!("no template {template}")));
    };
    let settings =
        settings.map_err(|e| ApiError::internal(&anyhow::anyhow!("the {template} template: {e}")))?;
    let body = DeployBody::from_settings(settings, &format!("from the {template} template"))
        .map_err(|e| ApiError::internal(&e.into()))?;
    // a template ships with the binary: the person chose it, so it gets the modules its code requires and declares
    let mut modules = apis::required_by(&body.bundle.files);
    modules.extend(body.bundle.apis.iter().cloned());
    let modules: Vec<String> = modules.into_iter().collect();
    Ok(json!(deploy_with(runtime, app, body, &GrantChange::Add { modules: &modules, by: "console" }).await?))
}

/// Make `revision` live again. One that needs modules the app has lost is held (`held: true`, with `extra`) unless
/// `accept`, which grants them as `by` and rolls back.
pub async fn rollback(runtime: &Runtime, app: &str, revision: &str, accept: bool, by: Option<&str>) -> Op {
    app_name(app)?;
    let by = grantor(by)?;
    match rollback_revision(runtime, app, revision, accept, by).await? {
        Rollback::Done => Ok(json!({ "app": app, "revision": revision, "held": false })),
        Rollback::Held(extra) => {
            Ok(json!({ "app": app, "revision": revision, "held": true, "extra": extra }))
        }
        Rollback::Unknown => Err(ApiError::not_found("no such revision")),
    }
}

// ---- module grants -----------------------------------------------------------------------------------------------

/// Who is recorded as granting: `console` unless the caller says `cli`, `dev` or `mcp`.
fn grantor(by: Option<&str>) -> Result<&str, ApiError> {
    neocloud_runtime::grantor(by).map_err(ApiError::bad_request)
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
    // no native module is offered until an app carries its own in its `.app.ntar` (NEOC-768)
    let offered: Vec<Value> = apis::OFFERED
        .iter()
        .map(|o| json!({ "module": o.name, "kind": apis::kind(o.name), "summary": o.summary }))
        .collect();
    Ok(
        json!({ "app": app, "granted": granted, "declared": declared, "pending": pending, "offered": offered }),
    )
}

/// Change the grants (`replace`: grant exactly `modules`, otherwise grant them as well), then answer the new view. Every
/// node that has the app loaded rebuilds its VMs.
pub async fn grants_set(
    runtime: &Runtime,
    app: &str,
    modules: &[String],
    replace: bool,
    by: Option<&str>,
) -> Op {
    app_name(app)?;
    let by = grantor(by)?;
    // `@neocloud/http` and `neocloud:http` are one module, held under the second name
    let modules = &apis::canonical_all(modules);
    apis::check_offered(modules).map_err(ApiError::bad_request)?;
    if let Some(reason) = native_refusal(runtime, app, modules).await? {
        return Err(ApiError::bad_request(reason));
    }
    if !runtime.store().app_exists(app).await? {
        return Err(ApiError::not_found(format!("no app {app}")));
    }
    let change =
        if replace { GrantChange::Replace { modules, by } } else { GrantChange::Add { modules, by } };
    runtime.store().change_grants(app, &change).await?;
    runtime.event(
        app,
        "-",
        "info",
        format!("{by} {} grants: {}", if replace { "set the" } else { "added to the" }, modules.join(", ")),
    );
    grants_view(runtime, app).await
}

/// Take a module back from the app and answer the new view; the app's VMs rebuild without it.
pub async fn grants_revoke(runtime: &Runtime, app: &str, module: &str, by: Option<&str>) -> Op {
    app_name(app)?;
    let by = grantor(by)?;
    let module = &*apis::canonical(module);
    if runtime.store().revoke_grant(app, module, by).await? {
        runtime.event(app, "-", "info", format!("{by} revoked {module}"));
    }
    grants_view(runtime, app).await
}

/// The app's module changes, newest first, each with who or what made it.
pub async fn grants_history(runtime: &Runtime, app: &str) -> Op {
    app_name(app)?;
    if !runtime.store().app_exists(app).await? {
        return Err(ApiError::not_found(format!("no app {app}")));
    }
    Ok(json!({ "history": runtime.store().grant_history(app, 100).await? }))
}

// ---- secrets, KV, SQL, logs, queues ------------------------------------------------------------------------------

pub async fn secret_names(runtime: &Runtime, app: &str) -> Op {
    app_name(app)?;
    json_of(runtime.store().secret_names(app).await?)
}

pub async fn set_secret(runtime: &Runtime, app: &str, secret: &str, value: &str) -> Result<(), ApiError> {
    app_name(app)?;
    if !valid_name(secret) || value.is_empty() {
        return Err(ApiError::bad_request(
            "use a secret name of letters, digits, - and _ and a non-empty value",
        ));
    }
    Ok(runtime.store().set_secret(app, secret, value).await?)
}

/// Whether there was a secret to delete.
pub async fn delete_secret(runtime: &Runtime, app: &str, secret: &str) -> Result<bool, ApiError> {
    app_name(app)?;
    Ok(runtime.store().delete_secret(app, secret).await?)
}

/// The KV store's scope (`<app>` or `<app>.<namespace>`) of the app's default namespace, or of a named one, shared or
/// not (what `kv://<app>/<namespace>` resolves to).
fn kv_scope(app: &str, namespace: Option<&str>) -> Result<String, ApiError> {
    app_name(app)?;
    match namespace.filter(|n| !n.is_empty()) {
        Some(namespace) => {
            name("a namespace", namespace)?;
            Ok(format!("{app}.{namespace}"))
        }
        None => Ok(app.to_owned()),
    }
}

/// The app's KV entries: its default namespace, or one of its named ones.
pub async fn kv_list(runtime: &Runtime, app: &str, namespace: Option<&str>, prefix: &str) -> Op {
    let scope = kv_scope(app, namespace)?;
    json_of(runtime.platform().kv.list(&scope, prefix, 1000).await?)
}

/// Remove a key from the app's default namespace or one of its named ones; whether there was one to remove.
pub async fn kv_delete(
    runtime: &Runtime,
    app: &str,
    namespace: Option<&str>,
    key: &str,
) -> Result<bool, ApiError> {
    let scope = kv_scope(app, namespace)?;
    if key.is_empty() {
        return Err(ApiError::bad_request("name the key to delete"));
    }
    Ok(runtime.platform().kv.delete(&scope, key).await?)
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
            matches!(first.as_str(), "select" | "with" | "values" | "table" | "show")
                || self.sql.to_lowercase().contains(" returning ")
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
    let pending: Map<String, Value> =
        queue.depth(app).await?.into_iter().map(|(queue, n)| (queue, json!(n))).collect();
    Ok(json!({ "adapter": queue.name(), "pending": pending, "dead_letters": queue.dead_letters(app).await? }))
}

/// Send a message to one of the app's queues; answers its id.
pub async fn send_message(runtime: &Runtime, app: &str, queue: &str, body: Value, delay: f64) -> Op {
    app_name(app)?;
    name("a queue", queue)?;
    if delay.is_nan() || !(0.0..=MAX_QUEUE_DELAY_SECS).contains(&delay) {
        return Err(ApiError::bad_request("a delay is between 0 and 86400 seconds (one day)"));
    }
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
    let loaded = resolve(runtime, app, invoke.revision.as_deref())
        .await
        .map_err(|e| ApiError::new(e.status, "the app is not available"))?;
    let method =
        Method::from_bytes(invoke.method.to_uppercase().as_bytes()).map_err(ApiError::bad_request)?;
    let (path, query) =
        invoke.path.split_once('?').map_or((invoke.path.as_str(), ""), |(path, query)| (path, query));
    let mut headers = HeaderMap::new();
    for (name, value) in &invoke.headers {
        if let (Ok(name), Ok(value)) = (name.parse::<HeaderName>(), HeaderValue::from_str(value)) {
            headers.insert(name, value);
        }
    }
    let request = crate::serve::Incoming {
        path: path.to_owned(),
        query: query.to_owned(),
        headers,
        body: invoke.body.unwrap_or_default().into(),
        method,
    };
    let response = respond(runtime, &loaded, request).await;
    let status = response.status().as_u16();
    let headers: Map<String, Value> = response
        .headers()
        .iter()
        .map(|(n, v)| (n.to_string(), json!(v.to_str().unwrap_or_default())))
        .collect();
    let bytes = to_bytes(response.into_body(), MAX_BUNDLE_BYTES).await.unwrap_or_default();
    let text = String::from_utf8_lossy(&bytes);
    let truncated = text.len() > MAX_INVOKE_BODY;
    let body = if truncated {
        text[..text.floor_char_boundary(MAX_INVOKE_BODY)].to_owned()
    } else {
        text.into_owned()
    };
    Ok(
        json!({ "status": status, "node": runtime.settings().node, "headers": headers, "body": body, "truncated": truncated }),
    )
}

// ---- the catalog -------------------------------------------------------------------------------------------------

pub async fn source_view(catalog: &Catalog, app: &str) -> Op {
    catalog.view(app).await?.ok_or_else(|| ApiError::not_found(format!("{app} isn't in the catalog")))
}

pub async fn source_add(catalog: &Catalog, app: &str, body: catalog::AddBody) -> Op {
    Ok(catalog.add(app, body).await?)
}

pub async fn source_remove(catalog: &Catalog, app: &str) -> Result<(), ApiError> {
    if catalog.remove(app).await? {
        Ok(())
    } else {
        Err(ApiError::not_found(format!("{app} isn't in the catalog")))
    }
}

pub async fn source_sync(catalog: &Catalog, app: &str) -> Op {
    Ok(catalog.sync(app, true).await?)
}

/// Accept a synced release: grant the app exactly the modules it declares and make it live.
pub async fn accept_release(catalog: &Catalog, app: &str, tag: &str, by: &str) -> Op {
    Ok(catalog.accept(app, tag, by).await?)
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
        return Err(ApiError::bad_request(
            "Luau adapters are supported for the telemetry port in this version",
        ));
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
    let adapter = NewAdapter {
        name: body.name,
        port: body.port,
        source: body.source,
        config,
        grants: body.grants,
        active: body.activate,
    };
    let installed = runtime.store().install(adapter).await?;
    Ok(
        json!({ "name": installed.name, "port": installed.port, "sha256": installed.sha256, "active": installed.active }),
    )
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
