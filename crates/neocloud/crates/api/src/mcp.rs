//! MCP (Streamable HTTP, stateless, JSON responses) at `/mcp`: the management API as agent tools. Guarded by the
//! same bearer token as the control API.

use crate::{
    errors::ApiError,
    ops::{self, InvokeBody, SqlBody},
};
use neocloud_runtime::{DeployBody, Runtime};
use neocloud_source::Catalog;
use axum::{
    Json,
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Response},
};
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

fn tools() -> Vec<Tool> {
    let app = || json!({ "app": string() });
    let with = |extra: Value, required: &[&str]| {
        let mut properties = app();
        if let (Some(base), Some(extra)) = (properties.as_object_mut(), extra.as_object()) {
            base.extend(extra.clone());
        }
        json!({ "type": "object", "properties": properties, "required": required, "additionalProperties": false })
    };
    let none = json!({ "type": "object", "properties": {}, "additionalProperties": false });
    vec![
        Tool { name: "platform_info", description: "Ports and their adapters, the modules apps can require, and the limits.", schema: none.clone() },
        Tool { name: "cluster_status", description: "Nodes, their health, and which apps each has loaded.", schema: none.clone() },
        Tool { name: "list_apps", description: "Apps and their active revisions.", schema: none.clone() },
        Tool { name: "list_revisions", description: "An app's revisions, newest first.", schema: with(json!({}), &["app"]) },
        Tool {
            name: "deploy_app",
            description: "Deploy a bundle: files maps paths to Luau (entry main.luau) and public/ static files. Goes live on every node at once; returns the revision, its preview URL, the app's granted modules and the declared ones still pending. An app can require only the modules it declares in apis and is granted: grant lists modules to grant with this deploy, grant_declared grants every declared one.",
            schema: with(
                json!({
                    "files": { "type": "object", "additionalProperties": { "type": "string" } },
                    "label": string(), "entry": string(),
                    "vars": { "type": "object", "additionalProperties": { "type": "string" } },
                    "crons": { "type": "array", "items": string() },
                    "queues": { "type": "object", "additionalProperties": { "type": "object" } },
                    "apis": { "type": "array", "items": string() },
                    "grant": { "type": "array", "items": string() },
                    "grant_declared": { "type": "boolean" }
                }),
                &["app", "files"],
            ),
        },
        Tool {
            name: "catalog_app",
            description: "A catalog app (installed from GitHub or GitLab releases): its source (host, location, asset pattern; never the token), auto-deploy, and its synced releases with their status (available, deployed, preview, failed with the error).",
            schema: with(json!({}), &["app"]),
        },
        Tool { name: "sync_releases", description: "Read a catalog app's releases now (and deploy the newest when auto-deploy is on).", schema: with(json!({}), &["app"]) },
        Tool {
            name: "deploy_release",
            description: "Deploy one of a catalog app's synced releases by tag (preview: true stores it as a preview revision instead).",
            schema: with(json!({ "tag": string(), "preview": { "type": "boolean" } }), &["app", "tag"]),
        },
        Tool {
            name: "accept_release",
            description: "Accept a catalog release that is held for approval (status needs-approval, it declares modules the app isn't granted): grants exactly the modules it declares and deploys it.",
            schema: with(json!({ "tag": string() }), &["app", "tag"]),
        },
        Tool {
            name: "list_grants",
            description: "The modules an app is granted, the ones its live revision declares, the declared ones still pending, and every module on offer with its kind and summary. An app's VM can require only granted modules.",
            schema: with(json!({}), &["app"]),
        },
        Tool {
            name: "grant_module",
            description: "Grant an app a module (such as neocloud:kv or lib:http); its loaded VMs rebuild on every node.",
            schema: with(json!({ "module": string() }), &["app", "module"]),
        },
        Tool {
            name: "revoke_module",
            description: "Take a module back from an app; its loaded VMs rebuild without it on every node.",
            schema: with(json!({ "module": string() }), &["app", "module"]),
        },
        Tool { name: "rollback_app", description: "Make an earlier revision active again.", schema: with(json!({ "revision": string() }), &["app", "revision"]) },
        Tool {
            name: "invoke_app",
            description: "Send a test request to an app (optionally to a preview revision) and return its response.",
            schema: with(json!({ "method": string(), "path": string(), "body": string(), "revision": string() }), &["app"]),
        },
        Tool {
            name: "read_logs",
            description: "An app's recent logs (prints, lib:log, handler errors), oldest first. Pass after (an id) to page forward.",
            schema: with(json!({ "after": { "type": "integer" }, "level": string(), "limit": { "type": "integer" } }), &["app"]),
        },
        Tool { name: "list_secrets", description: "Secret names (values are never returned).", schema: with(json!({}), &["app"]) },
        Tool { name: "set_secret", description: "Set a secret; loaded apps rebuild with it.", schema: with(json!({ "name": string(), "value": string() }), &["app", "name", "value"]) },
        Tool { name: "delete_secret", description: "Delete a secret.", schema: with(json!({ "name": string() }), &["app", "name"]) },
        Tool { name: "kv_list", description: "List an app's KV entries by prefix.", schema: with(json!({ "prefix": string() }), &["app"]) },
        Tool {
            name: "sql",
            description: "Run SQL in the app's own Postgres schema, as the app's role. Returns rows for queries, rows_affected otherwise.",
            schema: with(json!({ "sql": string(), "params": { "type": "array" } }), &["app", "sql"]),
        },
        Tool {
            name: "send_queue_message",
            description: "Send a message (any JSON) to one of the app's queues, optionally delayed in seconds.",
            schema: with(json!({ "queue": string(), "body": {}, "delay": { "type": "number" } }), &["app", "queue", "body"]),
        },
        Tool { name: "queue_status", description: "Pending counts and dead letters for an app.", schema: with(json!({}), &["app"]) },
        Tool { name: "redrive_dead_letters", description: "Send an app's dead letters back to their queues.", schema: with(json!({}), &["app"]) },
        Tool { name: "list_adapters", description: "Installed WASM adapters.", schema: none },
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

pub async fn handle(State(runtime): State<Arc<Runtime>>, State(catalog): State<Arc<Catalog>>, Json(message): Json<Value>) -> Response {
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
            ok(&id, json!({ "protocolVersion": version, "serverInfo": { "name": "neocloud", "version": env!("CARGO_PKG_VERSION") }, "capabilities": { "tools": {} } }))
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
                return fail(&id, -32602, "Unknown tool");
            }
            match call(&runtime, &catalog, name, args).await {
                Ok(value) => ok(&id, json!({ "content": [{ "type": "text", "text": value.to_string() }] })),
                Err(e) => ok(&id, json!({ "isError": true, "content": [{ "type": "text", "text": e.message }] })),
            }
        }
        _ => fail(&id, -32601, "Method not found"),
    }
}

fn arg<'a>(args: &'a Value, name: &str) -> Result<&'a str, ApiError> {
    args.get(name).and_then(Value::as_str).ok_or_else(|| ApiError::bad_request(format!("missing string argument `{name}`")))
}

fn text<'a>(args: &'a Value, name: &str) -> Option<&'a str> {
    args.get(name).and_then(Value::as_str)
}

/// Run one tool: read its arguments, call the operation, shape the answer. The operations check the names.
async fn call(runtime: &Arc<Runtime>, catalog: &Catalog, name: &str, args: Value) -> Result<Value, ApiError> {
    let app = || arg(&args, "app");
    Ok(match name {
        "platform_info" => {
            json!({ "adapters": runtime.platform().adapters, "modules": neocloud_sandbox::OFFERED, "call_budget_ms": runtime.settings().call_budget.as_millis() })
        }
        "cluster_status" => ops::nodes(runtime).await?,
        "list_apps" => ops::active_revisions(runtime).await?,
        "list_revisions" => ops::revisions(runtime, app()?).await?,
        "deploy_app" => {
            let mut body = args.clone();
            if let Some(object) = body.as_object_mut() {
                object.remove("app");
            }
            let body: DeployBody = serde_json::from_value(body).map_err(|x| ApiError::bad_request(format!("invalid bundle: {x}")))?;
            ops::deploy(runtime, app()?, body).await?
        }
        "catalog_app" => ops::source_view(catalog, app()?).await?,
        "sync_releases" => ops::source_sync(catalog, app()?).await?,
        "deploy_release" => {
            let preview = args.get("preview").and_then(Value::as_bool).unwrap_or(false);
            ops::deploy_release(catalog, app()?, arg(&args, "tag")?, !preview).await?
        }
        "accept_release" => ops::accept_release(catalog, app()?, arg(&args, "tag")?).await?,
        "list_grants" => ops::grants_view(runtime, app()?).await?,
        "grant_module" => ops::grants_set(runtime, app()?, &[arg(&args, "module")?.to_owned()], false, None).await?,
        "revoke_module" => ops::grants_revoke(runtime, app()?, arg(&args, "module")?).await?,
        "rollback_app" => ops::rollback(runtime, app()?, arg(&args, "revision")?).await?,
        "invoke_app" => {
            let invoke = InvokeBody {
                method: text(&args, "method").unwrap_or("GET").to_owned(),
                path: text(&args, "path").unwrap_or("/").to_owned(),
                body: text(&args, "body").map(str::to_owned),
                headers: std::collections::HashMap::new(),
                revision: text(&args, "revision").map(str::to_owned),
            };
            ops::invoke_app(runtime, app()?, invoke).await?
        }
        "read_logs" => {
            let after = args.get("after").and_then(Value::as_i64).unwrap_or(0);
            let limit = args.get("limit").and_then(Value::as_i64).unwrap_or(100);
            ops::logs(runtime, app()?, after, text(&args, "level"), limit).await?
        }
        "list_secrets" => ops::secret_names(runtime, app()?).await?,
        "set_secret" => {
            let secret = arg(&args, "name")?;
            ops::set_secret(runtime, app()?, secret, arg(&args, "value")?).await?;
            json!({ "set": secret })
        }
        "delete_secret" => json!({ "deleted": ops::delete_secret(runtime, app()?, arg(&args, "name")?).await? }),
        "kv_list" => ops::kv_list(runtime, app()?, None, text(&args, "prefix").unwrap_or_default()).await?,
        "sql" => {
            let body = SqlBody {
                sql: arg(&args, "sql")?.to_owned(),
                params: args.get("params").and_then(Value::as_array).cloned().unwrap_or_default(),
                rows: None,
            };
            ops::sql(runtime, app()?, body).await?
        }
        "send_queue_message" => {
            let delay = args.get("delay").and_then(Value::as_f64).unwrap_or(0.0);
            let body = args.get("body").cloned().unwrap_or(Value::Null);
            json!({ "id": ops::send_message(runtime, app()?, arg(&args, "queue")?, body, delay).await? })
        }
        "queue_status" => ops::queue_status(runtime, app()?).await?,
        "redrive_dead_letters" => json!({ "redriven": ops::redrive(runtime, app()?).await? }),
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
        _ => return Err(ApiError::bad_request("unknown tool")),
    })
}
