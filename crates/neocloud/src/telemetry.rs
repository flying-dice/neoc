//! The telemetry port: sinks that receive every batch of app log records. Several run at once.
//!
//! - `postgres` (always on): the `logs` table, written by `logs::Logs`; it feeds the console and `GET …/logs`.
//! - `stdout` (`NEOCLOUD_TELEMETRY_STDOUT=1`): JSON lines, for a container log collector.
//! - **Luau adapters:** a script uploaded through `POST /api/adapters`, stored in the platform store and run by every
//!   node on its own sandboxed neoc VM. The script returns `{ export_batch = function(batch) ... end }`; `batch` is
//!   one `lib:json` array handle, never tables. The adapter reaches the network only through
//!   `require("neocloud:adapter").request(...)`, checked against its grants (`lib:http` isn't offered), under a
//!   time budget and a memory cap. A failing sink is logged and doesn't affect the others or any request.
//!
//! Native modules for adapters (a vendor's client library) come later.

#![allow(clippy::needless_pass_by_value, clippy::disallowed_methods, clippy::unused_async)]

use crate::{
    logs::Record,
    modules::{Body, node},
    store::{ADAPTER_CHANNEL, Store},
    vm::{Platform, route_print, sandboxed_engine, within_budget},
};
use mlua_ir::{Object, Options};
use neoc_vm::{
    load_source,
    mlua::{self, Function, Lua, Table},
};
use neoc_vm_lib_json::json::{Array, Node};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::{Row, postgres::PgListener};
use std::{
    collections::BTreeMap,
    sync::{Arc, atomic::AtomicU64},
    time::Duration,
};
use tokio::sync::mpsc;

/// The modules an adapter may `require`. No `lib:http`: an adapter's network is `neocloud:adapter.request`.
pub const ADAPTER_MODULES: &[&str] = &[
    "std:time", "lib:base64", "lib:chrono", "lib:compress", "lib:crypto", "lib:hash", "lib:hex", "lib:hmac",
    "lib:json", "lib:random", "lib:text", "lib:url", "vnd:serde_json", "neocloud:adapter",
];

const BUDGET: Duration = Duration::from_secs(10);
const MEMORY: usize = 64 * 1024 * 1024;

/// One adapter's VM context.
pub struct AdapterContext {
    pub name: String,
    pub config: Value,
    /// Hosts (`name` or `name:port`) the adapter may reach.
    pub grants: Vec<String>,
    pub http: reqwest::Client,
}

fn adapter(lua: &Lua) -> mlua::Result<Arc<AdapterContext>> {
    lua.app_data_ref::<Arc<AdapterContext>>()
        .map(|ctx| Arc::clone(&ctx))
        .ok_or_else(|| mlua::Error::runtime("neocloud:adapter is only available to an adapter"))
}

/// How `adapter.request` sends.
#[derive(Debug, Clone, Default, Serialize, Deserialize, Options)]
#[serde(default, deny_unknown_fields)]
pub struct RequestOptions {
    /// Headers, by name.
    pub headers: BTreeMap<String, String>,
    /// Seconds the request may take (default 10).
    pub timeout: Option<f64>,
}

/// What a granted host answered: a handle.
#[derive(Clone, Debug, Object)]
#[shape(module = "neocloud:adapter")]
pub struct AdapterResponse {
    status: u16,
    body: Arc<Vec<u8>>,
}

#[mlua_ir::object(module = "neocloud:adapter")]
impl AdapterResponse {
    /// The status code.
    #[get]
    pub fn status(&self) -> u16 {
        self.status
    }

    /// The body as text.
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }

    /// The body parsed as JSON: a `lib:json` handle, a scalar, or `nil`.
    pub fn json(&self) -> mlua::Result<Option<Node>> {
        let value: Value =
            serde_json::from_slice(&self.body).map_err(|e| mlua::Error::runtime(format!("not JSON: {e}")))?;
        Ok(node(value))
    }
}

#[mlua_ir::module("neocloud:adapter")]
pub mod adapter_api {
    use super::{AdapterResponse, Body, Node, RequestOptions, adapter, node};
    use neoc_vm::mlua::{self, Lua};
    use std::{sync::Arc, time::Duration};

    /// This adapter's name.
    pub fn name(lua: &Lua) -> mlua::Result<String> {
        Ok(adapter(lua)?.name.clone())
    }

    /// The adapter's configuration: a `lib:json` handle (or `nil`).
    pub fn config(lua: &Lua) -> mlua::Result<Option<Node>> {
        Ok(node(adapter(lua)?.config.clone()))
    }

    /// One HTTP request to a granted host. `body` is text, or a handle or plain data sent as JSON. Raises for a
    /// host the adapter wasn't granted.
    #[host("Wait")]
    pub async fn request(
        lua: Lua,
        method: String,
        url: String,
        body: Option<Body>,
        options: Option<RequestOptions>,
    ) -> mlua::Result<AdapterResponse> {
        let ctx = adapter(&lua)?;
        let parsed = reqwest::Url::parse(&url).map_err(|e| mlua::Error::runtime(format!("bad url: {e}")))?;
        let host = parsed.host_str().unwrap_or_default().to_owned();
        let with_port = parsed.port_or_known_default().map_or(host.clone(), |port| format!("{host}:{port}"));
        if !ctx.grants.iter().any(|grant| *grant == host || *grant == with_port) {
            return Err(mlua::Error::runtime(format!("{with_port} is not granted to adapter {}", ctx.name)));
        }
        let method = reqwest::Method::from_bytes(method.to_uppercase().as_bytes()).map_err(mlua::Error::external)?;
        let options = options.unwrap_or_default();
        let mut request = ctx
            .http
            .request(method, parsed)
            .timeout(Duration::from_secs_f64(options.timeout.unwrap_or(10.0).clamp(0.1, 60.0)));
        for (name, value) in options.headers {
            request = request.header(name, value);
        }
        request = match body {
            None => request,
            Some(Body::Text(text)) => request.body(text),
            Some(Body::Json(input)) => request
                .header("content-type", "application/json")
                .body(serde_json::to_vec(&input.into_value()).map_err(mlua::Error::external)?),
        };
        let response = request.send().await.map_err(|e| mlua::Error::runtime(e.to_string()))?;
        let status = response.status().as_u16();
        let body = response.bytes().await.map_err(|e| mlua::Error::runtime(e.to_string()))?.to_vec();
        Ok(AdapterResponse { status, body: Arc::new(body) })
    }
}

/// A loaded Luau adapter: its VM and the function it exported.
pub struct LuauSink {
    pub name: String,
    lua: Lua,
    _life: neoc_vm::Life,
    export: Function,
    exclude: Vec<String>,
    deadline: Arc<AtomicU64>,
}

impl LuauSink {
    /// Load `source` on a sandboxed VM and take its `export_batch`. Also how an install is validated.
    pub async fn load(
        name: &str,
        source: &str,
        config: Value,
        grants: Vec<String>,
        http: reqwest::Client,
    ) -> anyhow::Result<Self> {
        let deadline = Arc::new(AtomicU64::new(0));
        let (lua, life) = sandboxed_engine(ADAPTER_MODULES, MEMORY, &deadline)?;
        let label = name.to_owned();
        route_print(&lua, move |line| tracing::info!(adapter = %label, "{line}"))?;
        let exclude = config
            .get("exclude_apps")
            .and_then(Value::as_array)
            .map(|apps| apps.iter().filter_map(Value::as_str).map(str::to_owned).collect())
            .unwrap_or_default();
        lua.set_app_data(Arc::new(AdapterContext { name: name.to_owned(), config, grants, http }));
        let chunk = load_source(&lua, source.as_bytes()).set_name(format!("=adapter/{name}")).call_async::<Table>(());
        let exports = within_budget(&deadline, BUDGET, chunk)
            .await
            .map_err(|e| anyhow::anyhow!("adapter {name} failed to load: {e}"))?;
        let export: Function = exports
            .get("export_batch")
            .map_err(|_| anyhow::anyhow!("adapter {name} must return {{ export_batch = function(batch) ... end }}"))?;
        Ok(Self { name: name.to_owned(), lua, _life: life, export, exclude, deadline })
    }

    async fn deliver(&self, records: &[Record]) -> Result<(), String> {
        use mlua_ir::IntoLuaRet as _;
        let items: Vec<Value> = records
            .iter()
            .filter(|r| !self.exclude.contains(&r.app))
            .filter_map(|r| serde_json::to_value(r).ok())
            .collect();
        if items.is_empty() {
            return Ok(());
        }
        // the whole batch is one Rust-held document; the adapter gets a handle onto it
        let batch = Array::from_items(items).into_lua_ret(&self.lua, "lib:json.Array").map_err(|e| e.to_string())?;
        within_budget(&self.deadline, BUDGET, self.export.call_async::<()>(batch)).await
    }
}

struct Sinks {
    luau: Vec<LuauSink>,
    stdout: bool,
    http: reqwest::Client,
}

impl Sinks {
    async fn reload(&mut self, store: &Store) -> anyhow::Result<()> {
        let rows = sqlx::query(
            "SELECT name, source, config, grants FROM adapters WHERE port = 'telemetry' AND active ORDER BY name",
        )
        .fetch_all(&store.pool)
        .await?;
        let mut luau = Vec::new();
        for row in rows {
            let name: String = row.get(0);
            let source: String = row.get(1);
            let config: Value = row.get(2);
            let grants: Vec<String> = serde_json::from_value(row.get(3)).unwrap_or_default();
            match LuauSink::load(&name, &source, config, grants, self.http.clone()).await {
                Ok(sink) => luau.push(sink),
                Err(error) => tracing::error!(adapter = %name, %error, "telemetry adapter failed to load"),
            }
        }
        tracing::info!(adapters = luau.len(), "telemetry adapters loaded");
        self.luau = luau;
        Ok(())
    }

    async fn deliver(&self, records: &[Record]) {
        if self.stdout {
            for record in records {
                if let Ok(line) = serde_json::to_string(record) {
                    println!("{line}");
                }
            }
        }
        for sink in &self.luau {
            if let Err(message) = sink.deliver(records).await {
                tracing::warn!(adapter = %sink.name, %message, "telemetry adapter failed a batch");
            }
        }
    }

    fn names(&self) -> Vec<String> {
        let mut names = vec!["postgres".to_owned()];
        if self.stdout {
            names.push("stdout".to_owned());
        }
        names.extend(self.luau.iter().map(|sink| format!("luau:{}", sink.name)));
        names
    }
}

/// Run the telemetry fan-out: batches from the log writer go to every sink; adapter changes reload them.
pub fn start(store: Store, platform: Arc<Platform>, mut batches: mpsc::Receiver<Vec<Record>>) {
    tokio::spawn(async move {
        let mut sinks = Sinks {
            luau: Vec::new(),
            stdout: std::env::var("NEOCLOUD_TELEMETRY_STDOUT").is_ok_and(|v| v == "1"),
            http: reqwest::Client::new(),
        };
        if let Err(error) = sinks.reload(&store).await {
            tracing::warn!(%error, "could not load telemetry adapters");
        }
        let _ = store.set_adapters(&platform.node, serde_json::json!({ "telemetry": sinks.names() })).await;
        let mut listener = PgListener::connect_with(&store.pool).await.ok();
        if let Some(listener) = listener.as_mut() {
            let _ = listener.listen(ADAPTER_CHANNEL).await;
        }
        loop {
            tokio::select! {
                batch = batches.recv() => match batch {
                    Some(records) => sinks.deliver(&records).await,
                    None => break,
                },
                changed = async {
                    match listener.as_mut() {
                        Some(listener) => listener.recv().await.ok(),
                        None => std::future::pending().await,
                    }
                } => {
                    if changed.is_some() {
                        if let Err(error) = sinks.reload(&store).await {
                            tracing::warn!(%error, "could not reload telemetry adapters");
                        }
                        let _ = store.set_adapters(&platform.node, serde_json::json!({ "telemetry": sinks.names() })).await;
                    }
                }
            }
        }
    });
}
