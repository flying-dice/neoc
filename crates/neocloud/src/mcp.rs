//! MCP (Streamable HTTP, stateless, JSON responses) at `/mcp`: the management API as agent tools. Guarded by the
//! same bearer token as the control API.

use crate::{
    api::{DeployBody, InvokeBody, SqlBody, do_deploy, do_invoke, returns_rows},
    bundle::valid_app,
    logs::Logs,
    runtime::Runtime,
};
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
            description: "Deploy a bundle: files maps paths to Luau (entry main.luau) and public/ static files. Goes live on every node at once; returns the revision and its preview URL.",
            schema: with(
                json!({
                    "files": { "type": "object", "additionalProperties": { "type": "string" } },
                    "label": string(), "entry": string(),
                    "vars": { "type": "object", "additionalProperties": { "type": "string" } },
                    "crons": { "type": "array", "items": string() },
                    "queues": { "type": "object", "additionalProperties": { "type": "object" } }
                }),
                &["app", "files"],
            ),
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
    Json(json!({ "jsonrpc": "2.0", "id": id, "result": result })).into_response()
}

fn fail(id: &Value, code: i32, message: &str) -> Response {
    Json(json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })).into_response()
}

pub async fn handle(State(runtime): State<Arc<Runtime>>, Json(message): Json<Value>) -> Response {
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
            match call(&runtime, name, args).await {
                Ok(value) => ok(&id, json!({ "content": [{ "type": "text", "text": value.to_string() }] })),
                Err(message) => ok(&id, json!({ "isError": true, "content": [{ "type": "text", "text": message }] })),
            }
        }
        _ => fail(&id, -32601, "Method not found"),
    }
}

fn arg<'a>(args: &'a Value, name: &str) -> Result<&'a str, String> {
    args.get(name).and_then(Value::as_str).ok_or_else(|| format!("missing string argument `{name}`"))
}

fn app_arg(args: &Value) -> Result<String, String> {
    let app = arg(args, "app")?;
    if valid_app(app) { Ok(app.to_owned()) } else { Err("use a lowercase app name".into()) }
}

async fn call(runtime: &Arc<Runtime>, name: &str, args: Value) -> Result<Value, String> {
    let e = |error: anyhow::Error| error.to_string();
    Ok(match name {
        "platform_info" => {
            json!({ "adapters": runtime.platform.adapters, "modules": crate::vm::OFFERED, "call_budget_ms": runtime.cfg.call_budget.as_millis() })
        }
        "cluster_status" => serde_json::to_value(runtime.store.nodes().await.map_err(e)?).map_err(|x| x.to_string())?,
        "list_apps" => json!(runtime.store.active_revisions().await.map_err(e)?),
        "list_revisions" => serde_json::to_value(runtime.store.revisions(&app_arg(&args)?).await.map_err(e)?).map_err(|x| x.to_string())?,
        "deploy_app" => {
            let app = app_arg(&args)?;
            let mut body = args.clone();
            if let Some(object) = body.as_object_mut() {
                object.remove("app");
            }
            let body: DeployBody = serde_json::from_value(body).map_err(|x| format!("invalid bundle: {x}"))?;
            do_deploy(runtime, &app, body).await.map_err(|(_, m)| m)?
        }
        "rollback_app" => {
            let app = app_arg(&args)?;
            let revision = arg(&args, "revision")?;
            if !runtime.store.rollback(&app, revision).await.map_err(e)? {
                return Err("no such revision".into());
            }
            json!({ "app": app, "revision": revision })
        }
        "invoke_app" => {
            let app = app_arg(&args)?;
            let invoke = InvokeBody {
                method: args.get("method").and_then(Value::as_str).unwrap_or("GET").to_owned(),
                path: args.get("path").and_then(Value::as_str).unwrap_or("/").to_owned(),
                body: args.get("body").and_then(Value::as_str).map(str::to_owned),
                headers: std::collections::HashMap::new(),
                revision: args.get("revision").and_then(Value::as_str).map(str::to_owned),
            };
            do_invoke(runtime, &app, invoke).await.map_err(|(_, m)| m)?
        }
        "read_logs" => {
            let app = app_arg(&args)?;
            let after = args.get("after").and_then(Value::as_i64).unwrap_or(0);
            let limit = args.get("limit").and_then(Value::as_i64).unwrap_or(100).clamp(1, 1000);
            let level = args.get("level").and_then(Value::as_str);
            serde_json::to_value(Logs::query(&runtime.store.pool, &app, after, level, limit).await.map_err(e)?).map_err(|x| x.to_string())?
        }
        "list_secrets" => json!(runtime.store.secret_names(&app_arg(&args)?).await.map_err(e)?),
        "set_secret" => {
            let app = app_arg(&args)?;
            runtime.store.set_secret(&app, arg(&args, "name")?, arg(&args, "value")?).await.map_err(e)?;
            json!({ "set": arg(&args, "name")? })
        }
        "delete_secret" => {
            let app = app_arg(&args)?;
            json!({ "deleted": runtime.store.delete_secret(&app, arg(&args, "name")?).await.map_err(e)? })
        }
        "kv_list" => {
            let app = app_arg(&args)?;
            let prefix = args.get("prefix").and_then(Value::as_str).unwrap_or_default();
            serde_json::to_value(runtime.platform.kv.list(&app, prefix, 1000).await.map_err(e)?).map_err(|x| x.to_string())?
        }
        "sql" => {
            let app = app_arg(&args)?;
            let body = SqlBody {
                sql: arg(&args, "sql")?.to_owned(),
                params: args.get("params").and_then(Value::as_array).cloned().unwrap_or_default(),
                rows: None,
            };
            if returns_rows(&body) {
                json!({ "rows": runtime.platform.sql.query(&app, &body.sql, body.params).await.map_err(e)? })
            } else {
                runtime.platform.sql.exec(&app, &body.sql, body.params).await.map_err(e)?
            }
        }
        "send_queue_message" => {
            let app = app_arg(&args)?;
            let queue = arg(&args, "queue")?;
            let delay = args.get("delay").and_then(Value::as_f64).unwrap_or(0.0).clamp(0.0, 86_400.0);
            let body = args.get("body").cloned().unwrap_or(Value::Null);
            json!({ "id": runtime.platform.queue.send(&app, queue, body, delay).await.map_err(e)? })
        }
        "queue_status" => {
            let app = app_arg(&args)?;
            let pending: serde_json::Map<String, Value> =
                runtime.platform.queue.depth(&app).await.map_err(e)?.into_iter().map(|(q, n)| (q, json!(n))).collect();
            json!({ "adapter": runtime.platform.queue.name(), "pending": pending, "dead_letters": runtime.platform.queue.dead_letters(&app).await.map_err(e)? })
        }
        "redrive_dead_letters" => json!({ "redriven": runtime.platform.queue.redrive(&app_arg(&args)?).await.map_err(e)? }),
        "list_adapters" => {
            let rows = sqlx::query_scalar::<_, Value>(
                "SELECT json_build_object('name', name, 'port', port, 'active', active, 'sha256', sha256, 'grants', grants) FROM adapters ORDER BY name",
            )
            .fetch_all(&runtime.store.pool)
            .await
            .map_err(|x| x.to_string())?;
            json!(rows)
        }
        _ => return Err("unknown tool".into()),
    })
}
