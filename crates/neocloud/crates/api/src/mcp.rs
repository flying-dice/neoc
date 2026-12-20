//! MCP (Streamable HTTP, stateless, JSON responses) at `/mcp`: the management API as agent tools. Guarded by the
//! same bearer token as the control API.

use crate::{
    ApiSettings, Assets,
    errors::ApiError,
    ops::{self, InvokeBody, SqlBody},
};
use axum::{
    Json,
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use neocloud_runtime::{DeployBody, Runtime};
use neocloud_source::{Catalog, catalog::AddBody};
use serde_json::{Value, json};
use std::sync::Arc;

const VERSIONS: &[&str] = &["2025-11-25", "2025-06-18", "2025-03-26"];

struct Tool {
    name: &'static str,
    description: &'static str,
    schema: Value,
}

fn string() -> Value {
    json!({ "type": "string" })
}

/// Every tool, by area: the apps and their deployments, releases, grants, data, adapters.
fn tools() -> Vec<Tool> {
    let mut all = app_tools();
    for group in [release_tools(), grant_tools(), data_tools(), adapter_tools()] {
        all.extend(group);
    }
    all
}

/// A tool's arguments: `app` and `extra`.
fn with(extra: &Value, required: &[&str]) -> Value {
    let mut properties = json!({ "app": {
        "type": "string",
        "description": "The app: its name, or <namespace>~<app> for an app in a namespace"
    } });
    if let (Some(base), Some(extra)) = (properties.as_object_mut(), extra.as_object()) {
        base.extend(extra.clone());
    }
    json!({ "type": "object", "properties": properties, "required": required, "additionalProperties": false })
}

fn no_arguments() -> Value {
    json!({ "type": "object", "properties": {}, "additionalProperties": false })
}

fn app_tools() -> Vec<Tool> {
    vec![
        Tool {
            name: "platform_info",
            description: "What this node offers: ports and their adapters, the modules (platform, library, native), the limits, and whether the API needs a token and secrets are encrypted.",
            schema: no_arguments(),
        },
        Tool {
            name: "cluster_status",
            description: "Nodes, their health, and which apps each has loaded.",
            schema: no_arguments(),
        },
        Tool { name: "list_apps", description: "Apps and their active revisions.", schema: no_arguments() },
        Tool {
            name: "list_projects",
            description: "Every app with what its active revision holds (the console's project cards).",
            schema: no_arguments(),
        },
        Tool {
            name: "init_app",
            description: "Create an app from a template bundled in the binary (hello), granting the modules the template's code requires and declares. Refused when the app exists.",
            schema: with(&json!({ "template": string() }), &["app", "template"]),
        },
        Tool {
            name: "delete_app",
            description: "Delete an app and everything it owns on every node: revisions, grants and their history, secrets, logs, KV, its SQL schema and role, queues and dead letters, cache, and its catalog source. Refused while other apps have exact references to resources it shares (the answer says which) unless force is true.",
            schema: with(&json!({ "force": { "type": "boolean" } }), &["app"]),
        },
        Tool {
            name: "list_revisions",
            description: "An app's revisions, newest first.",
            schema: with(&json!({}), &["app"]),
        },
        Tool {
            name: "get_revision",
            description: "One revision's bundle (files, vars, crons, queues, apis, resources, bindings), as deployed.",
            schema: with(&json!({ "revision": string() }), &["app", "revision"]),
        },
        Tool {
            name: "deploy_app",
            description: "Deploy a bundle: files maps paths to Luau (entry main.luau) and public/ static files. Goes live on every node at once; returns the revision, its preview URL, the app's granted modules and the declared ones still pending. An app can require only the modules it declares in apis and is granted: grant lists modules to grant with this deploy, grant_declared grants every declared one.",
            schema: with(
                &json!({
                    "files": { "type": "object", "additionalProperties": { "type": "string" } },
                    "label": string(), "entry": string(),
                    "vars": { "type": "object", "additionalProperties": { "type": "string" } },
                    "crons": { "type": "array", "items": string() },
                    "queues": { "type": "object", "additionalProperties": { "type": "object" } },
                    "apis": { "type": "array", "items": string() },
                    "resources": { "type": "object" }, "exports": { "type": "object" },
                    "resource_allowlist": { "type": "array", "items": { "type": "string" } },
                    "grant": { "type": "array", "items": string() },
                    "grant_declared": { "type": "boolean" }
                }),
                &["app", "files"],
            ),
        },
        Tool {
            name: "rollback_app",
            description: "Make an earlier revision active again. A revision that needs a module the app is no longer granted is held for approval (held: true, extra lists the modules) and the live revision keeps serving; accept: true grants those modules and rolls back.",
            schema: with(
                &json!({ "revision": string(), "accept": { "type": "boolean" } }),
                &["app", "revision"],
            ),
        },
        Tool {
            name: "invoke_app",
            description: "Send a test request to an app (optionally to a preview revision) and return its response.",
            schema: with(
                &json!({ "method": string(), "path": string(), "body": string(), "revision": string() }),
                &["app"],
            ),
        },
        Tool {
            name: "read_logs",
            description: "An app's recent logs (prints, @neoc/log, handler errors), oldest first. Pass after (an id) to page forward.",
            schema: with(
                &json!({ "after": { "type": "integer" }, "level": string(), "limit": { "type": "integer" } }),
                &["app"],
            ),
        },
    ]
}

fn release_tools() -> Vec<Tool> {
    vec![
        Tool {
            name: "add_source",
            description: "Install an app from releases, or change its source: kind (github or gitlab), url (self-hosted host, optional), location (the repository), token (left out keeps the stored one; empty removes it), asset (a name pattern), auto_deploy, previews. Answers the catalog view (never the token).",
            schema: with(
                &json!({
                    "kind": string(), "url": string(), "location": string(), "token": string(), "asset": string(),
                    "auto_deploy": { "type": "boolean" }, "previews": { "type": "boolean" }
                }),
                &["app", "location"],
            ),
        },
        Tool {
            name: "remove_source",
            description: "Stop following an app's releases: the source and the synced releases go; the app, its revisions and its data stay.",
            schema: with(&json!({}), &["app"]),
        },
        Tool {
            name: "catalog_app",
            description: "A catalog app (installed from GitHub or GitLab releases): its source (host, location, asset pattern; never the token), auto-deploy, and its synced releases with their status (available, deployed, preview, failed with the error).",
            schema: with(&json!({}), &["app"]),
        },
        Tool {
            name: "sync_releases",
            description: "Read a catalog app's releases now (and deploy the newest when auto-deploy is on).",
            schema: with(&json!({}), &["app"]),
        },
        Tool {
            name: "deploy_release",
            description: "Deploy one of a catalog app's synced releases by tag (preview: true stores it as a preview revision instead).",
            schema: with(&json!({ "tag": string(), "preview": { "type": "boolean" } }), &["app", "tag"]),
        },
        Tool {
            name: "accept_release",
            description: "Accept a catalog release that is held for approval (status needs-approval, it declares modules the app isn't granted): sets the app's grants to exactly the modules it declares (recorded as made by mcp) and deploys it.",
            schema: with(&json!({ "tag": string() }), &["app", "tag"]),
        },
    ]
}

fn grant_tools() -> Vec<Tool> {
    vec![
        Tool {
            name: "list_grants",
            description: "The modules an app is granted, the ones its live revision declares, the declared ones still pending, and every module on offer with its kind and summary. An app's VM can require only granted modules.",
            schema: with(&json!({}), &["app"]),
        },
        Tool {
            name: "set_grants",
            description: "Replace the app's grants with exactly these modules (recorded as made by mcp); its loaded VMs rebuild on every node.",
            schema: with(&json!({ "modules": { "type": "array", "items": string() } }), &["app", "modules"]),
        },
        Tool {
            name: "grant_module",
            description: "Grant an app a module (such as neocloud:kv or @neoc/http); its loaded VMs rebuild on every node. Recorded as made by mcp in the app's grant history.",
            schema: with(&json!({ "module": string() }), &["app", "module"]),
        },
        Tool {
            name: "revoke_module",
            description: "Take a module back from an app; its loaded VMs rebuild without it on every node. Recorded as made by mcp in the app's grant history.",
            schema: with(&json!({ "module": string() }), &["app", "module"]),
        },
        Tool {
            name: "grant_history",
            description: "An app's module changes, newest first: each grant or revoke with who or what made it (console, cli, dev, mcp, install).",
            schema: with(&json!({}), &["app"]),
        },
    ]
}

fn data_tools() -> Vec<Tool> {
    vec![
        Tool {
            name: "list_secrets",
            description: "Secret names (values are never returned).",
            schema: with(&json!({}), &["app"]),
        },
        Tool {
            name: "set_secret",
            description: "Set a secret; loaded apps rebuild with it.",
            schema: with(&json!({ "name": string(), "value": string() }), &["app", "name", "value"]),
        },
        Tool {
            name: "delete_secret",
            description: "Delete a secret.",
            schema: with(&json!({ "name": string() }), &["app", "name"]),
        },
        Tool {
            name: "kv_list",
            description: "List an app's KV entries by prefix, in its default namespace or a named one (such as registry for kv://<app>/registry).",
            schema: with(&json!({ "prefix": string(), "namespace": string() }), &["app"]),
        },
        Tool {
            name: "kv_delete",
            description: "Delete a key from an app's KV store, in its default namespace or a named one (such as registry for kv://<app>/registry). Answers whether there was one.",
            schema: with(&json!({ "key": string(), "namespace": string() }), &["app", "key"]),
        },
        Tool {
            name: "sql",
            description: "Run SQL in the app's own Postgres schema, as the app's role. Returns rows for queries, rows_affected otherwise.",
            schema: with(&json!({ "sql": string(), "params": { "type": "array" } }), &["app", "sql"]),
        },
        Tool {
            name: "send_queue_message",
            description: "Send a message (any JSON) to one of the app's queues, optionally delayed in seconds.",
            schema: with(
                &json!({ "queue": string(), "body": {}, "delay": { "type": "number" } }),
                &["app", "queue", "body"],
            ),
        },
        Tool {
            name: "queue_status",
            description: "Pending counts and dead letters for an app.",
            schema: with(&json!({}), &["app"]),
        },
        Tool {
            name: "redrive_dead_letters",
            description: "Send an app's dead letters back to their queues.",
            schema: with(&json!({}), &["app"]),
        },
    ]
}

fn adapter_tools() -> Vec<Tool> {
    vec![
        Tool {
            name: "list_adapters",
            description: "Installed telemetry adapters (Luau).",
            schema: no_arguments(),
        },
        Tool {
            name: "install_adapter",
            description: "Install a telemetry adapter: Luau source returning { export_batch = function(batch) ... end }. It is loaded once to check it, then runs on every node; grants lists the hosts (name or name:port) it may reach. Installing runs code on the platform: it needs the same token as every other tool.",
            schema: json!({
                "type": "object",
                "properties": {
                    "name": string(), "port": string(), "source": string(), "config": { "type": "object" },
                    "grants": { "type": "array", "items": string() }, "activate": { "type": "boolean" }
                },
                "required": ["name", "port", "source"], "additionalProperties": false
            }),
        },
        Tool {
            name: "set_adapter_active",
            description: "Turn an installed telemetry adapter on or off.",
            schema: json!({ "type": "object", "properties": { "name": string(), "active": { "type": "boolean" } }, "required": ["name", "active"], "additionalProperties": false }),
        },
        Tool {
            name: "remove_adapter",
            description: "Uninstall a telemetry adapter.",
            schema: json!({ "type": "object", "properties": { "name": string() }, "required": ["name"], "additionalProperties": false }),
        },
    ]
}

fn ok(id: &Value, result: Value) -> Response {
    let mut reply = json!({ "jsonrpc": "2.0", "id": id });
    reply["result"] = result;
    Json(reply).into_response()
}

fn fail(id: &Value, code: i32, message: &str) -> Response {
    Json(json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })).into_response()
}

pub async fn handle(
    State(runtime): State<Arc<Runtime>>,
    State(catalog): State<Arc<Catalog>>,
    State(assets): State<Arc<dyn Assets>>,
    State(settings): State<Arc<ApiSettings>>,
    Json(message): Json<Value>,
) -> Response {
    let id = message.get("id").cloned().unwrap_or(Value::Null);
    let Some(method) = message.get("method").and_then(Value::as_str) else {
        return fail(&Value::Null, -32600, "Invalid Request");
    };
    if message.get("id").is_none() {
        return StatusCode::ACCEPTED.into_response(); // a notification
    }
    let params = message.get("params").cloned().unwrap_or_else(|| json!({}));
    match method {
        "initialize" => {
            let requested = params.get("protocolVersion").and_then(Value::as_str).unwrap_or_default();
            let version = VERSIONS.iter().find(|v| **v == requested).copied().unwrap_or(VERSIONS[0]);
            ok(
                &id,
                json!({ "protocolVersion": version, "serverInfo": { "name": "neocloud", "version": env!("CARGO_PKG_VERSION") }, "capabilities": { "tools": {} } }),
            )
        }
        "ping" => ok(&id, json!({})),
        "tools/list" => ok(
            &id,
            json!({ "tools": tools().into_iter().map(|t| json!({ "name": t.name, "description": t.description, "inputSchema": t.schema })).collect::<Vec<_>>() }),
        ),
        "tools/call" => {
            let name = params.get("name").and_then(Value::as_str).unwrap_or_default();
            let args = params.get("arguments").cloned().unwrap_or_else(|| json!({}));
            if !tools().iter().any(|t| t.name == name) {
                let known: Vec<&str> = tools().iter().map(|t| t.name).collect();
                return fail(
                    &id,
                    -32602,
                    &format!("Unknown tool `{name}`: call tools/list; the tools are {}", known.join(", ")),
                );
            }
            match call(&runtime, &catalog, (assets.as_ref(), &settings), name, args).await {
                Ok(value) => ok(&id, json!({ "content": [{ "type": "text", "text": value.to_string() }] })),
                Err(e) => {
                    ok(&id, json!({ "isError": true, "content": [{ "type": "text", "text": e.message }] }))
                }
            }
        }
        _ => fail(&id, -32601, "Method not found"),
    }
}

fn arg<'a>(args: &'a Value, name: &str) -> Result<&'a str, ApiError> {
    args.get(name)
        .and_then(Value::as_str)
        .ok_or_else(|| ApiError::bad_request(format!("missing string argument `{name}`")))
}

/// The arguments without `app`, which names the app and isn't part of the body the operation reads.
fn without_app(args: &Value) -> Value {
    let mut body = args.clone();
    if let Some(object) = body.as_object_mut() {
        object.remove("app");
    }
    body
}

fn text<'a>(args: &'a Value, name: &str) -> Option<&'a str> {
    args.get(name).and_then(Value::as_str)
}

/// Run one tool: read its arguments, call the operation, shape the answer. The operations check the names.
async fn call(
    runtime: &Arc<Runtime>,
    catalog: &Catalog,
    platform: (&dyn Assets, &ApiSettings),
    name: &str,
    args: Value,
) -> Result<Value, ApiError> {
    if let Some(done) = call_apps(runtime, platform, name, &args).await? {
        return Ok(done);
    }
    if let Some(done) = call_releases(catalog, name, &args).await? {
        return Ok(done);
    }
    if let Some(done) = call_grants(runtime, name, &args).await? {
        return Ok(done);
    }
    if let Some(done) = call_data(runtime, name, &args).await? {
        return Ok(done);
    }
    call_adapters(runtime, name, &args).await?.ok_or_else(|| ApiError::bad_request("unknown tool"))
}

async fn call_apps(
    runtime: &Arc<Runtime>,
    (assets, settings): (&dyn Assets, &ApiSettings),
    name: &str,
    args: &Value,
) -> Result<Option<Value>, ApiError> {
    let app = || arg(args, "app");
    Ok(Some(match name {
        "platform_info" => ops::platform(runtime, settings).await,
        "cluster_status" => ops::nodes(runtime).await?,
        "list_apps" => ops::active_revisions(runtime).await?,
        "list_projects" => ops::projects(runtime).await?,
        "init_app" => ops::init_from_template(runtime, assets, app()?, arg(args, "template")?).await?,
        "delete_app" => {
            ops::delete_app(runtime, app()?, args.get("force").and_then(Value::as_bool).unwrap_or(false))
                .await?
        }
        "list_revisions" => ops::revisions(runtime, app()?).await?,
        "get_revision" => ops::bundle(runtime, app()?, arg(args, "revision")?).await?,
        "deploy_app" => {
            let mut body: DeployBody = serde_json::from_value(without_app(args))
                .map_err(|x| ApiError::bad_request(format!("invalid bundle: {x}")))?;
            body.granted_by = Some("mcp".to_owned());
            ops::deploy(runtime, app()?, body).await?
        }
        "rollback_app" => {
            let accept = args.get("accept").and_then(Value::as_bool).unwrap_or(false);
            ops::rollback(runtime, app()?, arg(args, "revision")?, accept, Some("mcp")).await?
        }
        "invoke_app" => {
            let invoke = InvokeBody {
                method: text(args, "method").unwrap_or("GET").to_owned(),
                path: text(args, "path").unwrap_or("/").to_owned(),
                body: text(args, "body").map(str::to_owned),
                headers: std::collections::HashMap::new(),
                revision: text(args, "revision").map(str::to_owned),
            };
            ops::invoke_app(runtime, app()?, invoke).await?
        }
        "read_logs" => {
            let after = args.get("after").and_then(Value::as_i64).unwrap_or(0);
            let limit = args.get("limit").and_then(Value::as_i64).unwrap_or(100);
            ops::logs(runtime, app()?, after, text(args, "level"), limit).await?
        }
        _ => return Ok(None),
    }))
}

async fn call_releases(catalog: &Catalog, name: &str, args: &Value) -> Result<Option<Value>, ApiError> {
    let app = || arg(args, "app");
    Ok(Some(match name {
        "add_source" => {
            let body: AddBody = serde_json::from_value(without_app(args))
                .map_err(|x| ApiError::bad_request(format!("invalid source: {x}")))?;
            ops::source_add(catalog, app()?, body).await?
        }
        "remove_source" => {
            ops::source_remove(catalog, app()?).await?;
            json!({ "app": app()?, "removed": true })
        }
        "catalog_app" => ops::source_view(catalog, app()?).await?,
        "sync_releases" => ops::source_sync(catalog, app()?).await?,
        "deploy_release" => {
            let preview = args.get("preview").and_then(Value::as_bool).unwrap_or(false);
            ops::deploy_release(catalog, app()?, arg(args, "tag")?, !preview).await?
        }
        "accept_release" => ops::accept_release(catalog, app()?, arg(args, "tag")?, "mcp").await?,
        _ => return Ok(None),
    }))
}

async fn call_grants(runtime: &Arc<Runtime>, name: &str, args: &Value) -> Result<Option<Value>, ApiError> {
    let app = || arg(args, "app");
    Ok(Some(match name {
        "list_grants" => ops::grants_view(runtime, app()?).await?,
        "set_grants" => {
            let modules: Vec<String> = args
                .get("modules")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|m| m.as_str().map(str::to_owned))
                .collect();
            ops::grants_set(runtime, app()?, &modules, true, Some("mcp")).await?
        }
        "grant_module" => {
            ops::grants_set(runtime, app()?, &[arg(args, "module")?.to_owned()], false, Some("mcp")).await?
        }
        "revoke_module" => ops::grants_revoke(runtime, app()?, arg(args, "module")?, Some("mcp")).await?,
        "grant_history" => ops::grants_history(runtime, app()?).await?,
        _ => return Ok(None),
    }))
}

async fn call_data(runtime: &Arc<Runtime>, name: &str, args: &Value) -> Result<Option<Value>, ApiError> {
    let app = || arg(args, "app");
    Ok(Some(match name {
        "list_secrets" => ops::secret_names(runtime, app()?).await?,
        "set_secret" => {
            let secret = arg(args, "name")?;
            ops::set_secret(runtime, app()?, secret, arg(args, "value")?).await?;
            json!({ "app": app()?, "set": secret })
        }
        "delete_secret" => {
            json!({ "app": app()?, "deleted": ops::delete_secret(runtime, app()?, arg(args, "name")?).await? })
        }
        "kv_list" => {
            ops::kv_list(runtime, app()?, text(args, "namespace"), text(args, "prefix").unwrap_or_default())
                .await?
        }
        "kv_delete" => {
            let (app, key) = (app()?, arg(args, "key")?);
            let deleted = ops::kv_delete(runtime, app, text(args, "namespace"), key).await?;
            json!({ "app": app, "key": key, "deleted": deleted })
        }
        "sql" => {
            let body = SqlBody {
                sql: arg(args, "sql")?.to_owned(),
                params: args.get("params").and_then(Value::as_array).cloned().unwrap_or_default(),
                rows: None,
            };
            ops::sql(runtime, app()?, body).await?
        }
        "send_queue_message" => {
            let delay = args.get("delay").and_then(Value::as_f64).unwrap_or(0.0);
            let body = args.get("body").cloned().unwrap_or(Value::Null);
            json!({ "id": ops::send_message(runtime, app()?, arg(args, "queue")?, body, delay).await? })
        }
        "queue_status" => ops::queue_status(runtime, app()?).await?,
        "redrive_dead_letters" => json!({ "app": app()?, "redriven": ops::redrive(runtime, app()?).await? }),
        _ => return Ok(None),
    }))
}

async fn call_adapters(runtime: &Arc<Runtime>, name: &str, args: &Value) -> Result<Option<Value>, ApiError> {
    Ok(Some(match name {
        "list_adapters" => {
            let adapters = ops::list_adapters(runtime).await?;
            let rows: Vec<Value> = adapters
                .as_array()
                .into_iter()
                .flatten()
                .map(|a| json!({ "name": a["name"], "port": a["port"], "active": a["active"], "sha256": a["sha256"], "grants": a["grants"] }))
                .collect();
            json!(rows)
        }
        "install_adapter" => {
            let body = serde_json::from_value(args.clone())
                .map_err(|x| ApiError::bad_request(format!("invalid adapter: {x}")))?;
            ops::install_adapter(runtime, body).await?
        }
        "set_adapter_active" => {
            ops::set_adapter_active(
                runtime,
                arg(args, "name")?,
                args.get("active").and_then(Value::as_bool).unwrap_or(true),
            )
            .await?
        }
        "remove_adapter" => {
            ops::remove_adapter(runtime, arg(args, "name")?).await?;
            json!({ "removed": arg(args, "name")? })
        }
        _ => return Ok(None),
    }))
}
