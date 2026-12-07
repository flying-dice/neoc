//! The telemetry fan-out: sinks that receive every batch of app log records. Several run at once.
//!
//! - `postgres` (always on): the `logs` table, written by `neocloud_store::logs::start`; it feeds the console and
//!   `GET …/logs`.
//! - `stdout` (`NEOCLOUD_TELEMETRY_STDOUT=1`): JSON lines, for a container log collector.
//! - **Luau adapters:** a script uploaded through `POST /api/adapters`, stored in the platform store and run by every
//!   node on its own sandboxed neoc VM. The script returns `{ export_batch = function(batch) ... end }`; `batch` is
//!   one `@neoc/json` array handle, never tables. The adapter reaches the network only through
//!   `require("neocloud:adapter").request(...)`, checked against its grants (`@neoc/http` isn't offered), under a
//!   time budget and a memory cap. A failing sink is logged and doesn't affect the others or any request.
//!
//! Native modules for adapters (a vendor's client library) come later.

use mlua_ir::{Object, Options};
use neoc_vm::{
    load_source,
    mlua::{self, Function, Lua, Table},
};
use neoc_vm_lib_json::json::{Array, Node};
use neocloud_ports::{AdapterRegistry, AdapterValidator, BoxFuture, Record};
use neocloud_sandbox::{
    modules::{Body, json_handle},
    route_print, sandboxed_engine, within_budget,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    sync::{Arc, atomic::AtomicU64},
    time::Duration,
};
use tokio::sync::mpsc;

/// The modules an adapter may `require`. No `@neoc/http`: an adapter's network is `neocloud:adapter.request`.
pub const ADAPTER_MODULES: &[&str] = &[
    "@neoc/time",
    "@neoc/base64",
    "@neoc/chrono",
    "@neoc/compress",
    "@neoc/crypto",
    "@neoc/hash",
    "@neoc/hex",
    "@neoc/hmac",
    "@neoc/json",
    "@neoc/random",
    "@neoc/text",
    "@neoc/url",
    "neocloud:adapter",
];

const BUDGET: Duration = Duration::from_secs(10);
const MEMORY: usize = 64 * 1024 * 1024;
/// The most of a response an adapter may read.
const MAX_RESPONSE: usize = 8 * 1024 * 1024;
/// The request time an adapter may ask for, in seconds.
const TIMEOUT_RANGE: (f64, f64) = (0.1, 60.0);
const DEFAULT_TIMEOUT: f64 = 10.0;

/// The HTTP client adapters share. It follows no redirects: the grant is checked on the URL the adapter gave, and a
/// granted host must not be able to send the request on to one that isn't.
pub fn http_client() -> reqwest::Client {
    reqwest::Client::builder().redirect(reqwest::redirect::Policy::none()).build().unwrap_or_default()
}

/// The time an adapter's request may take: its `timeout` option kept inside the range; the default when it is not a
/// number (`from_secs_f64` panics on NaN).
fn request_timeout(requested: Option<f64>) -> Duration {
    let seconds = requested
        .filter(|t| t.is_finite())
        .unwrap_or(DEFAULT_TIMEOUT)
        .clamp(TIMEOUT_RANGE.0, TIMEOUT_RANGE.1);
    Duration::from_secs_f64(seconds)
}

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

    /// The body parsed as JSON: a `@neoc/json` handle, a scalar, or `nil`.
    pub fn json(&self) -> mlua::Result<Option<Node>> {
        let value: Value =
            serde_json::from_slice(&self.body).map_err(|e| mlua::Error::runtime(format!("not JSON: {e}")))?;
        Ok(json_handle(value))
    }
}

// the macro registers the async host function with `create_async_function`
#[allow(clippy::disallowed_methods)]
#[mlua_ir::module("neocloud:adapter")]
pub mod adapter_api {
    use super::{
        AdapterResponse, Body, MAX_RESPONSE, Node, RequestOptions, adapter, json_handle, request_timeout,
    };
    use neoc_vm::mlua::{self, Lua};
    use std::sync::Arc;

    /// This adapter's name.
    pub fn name(lua: &Lua) -> mlua::Result<String> {
        Ok(adapter(lua)?.name.clone())
    }

    /// The adapter's configuration: a `@neoc/json` handle (or `nil`).
    pub fn config(lua: &Lua) -> mlua::Result<Option<Node>> {
        Ok(json_handle(adapter(lua)?.config.clone()))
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
        let method =
            reqwest::Method::from_bytes(method.to_uppercase().as_bytes()).map_err(mlua::Error::external)?;
        let options = options.unwrap_or_default();
        let mut request = ctx.http.request(method, parsed).timeout(request_timeout(options.timeout));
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
        let mut response = request.send().await.map_err(|e| mlua::Error::runtime(e.to_string()))?;
        let status = response.status().as_u16();
        let mut body = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(|e| mlua::Error::runtime(e.to_string()))? {
            body.extend_from_slice(&chunk);
            if body.len() > MAX_RESPONSE {
                return Err(mlua::Error::runtime("the response is over 8 MiB"));
            }
        }
        Ok(AdapterResponse { status, body: Arc::new(body) })
    }
}

/// Validates an uploaded adapter by loading it once, so a broken one is refused instead of failing on every node.
pub struct LuauValidator;

impl AdapterValidator for LuauValidator {
    fn validate<'a>(
        &'a self,
        name: &'a str,
        source: &'a str,
        config: Value,
        grants: Vec<String>,
    ) -> BoxFuture<'a, Result<(), String>> {
        Box::pin(async move {
            LuauSink::load(name, source, config, grants, http_client())
                .await
                .map(|_| ())
                .map_err(|e| e.to_string())
        })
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
        let (lua, life) = sandboxed_engine(
            &neoc_vm::PackageConfig::default().allowing(ADAPTER_MODULES),
            MEMORY,
            &deadline,
        )?;
        let label = name.to_owned();
        route_print(&lua, move |line| tracing::info!(adapter = %label, "{line}"))?;
        let exclude = config
            .get("exclude_apps")
            .and_then(Value::as_array)
            .map_or_else(Vec::new, |apps| apps.iter().filter_map(Value::as_str).map(str::to_owned).collect());
        lua.set_app_data(Arc::new(AdapterContext { name: name.to_owned(), config, grants, http }));
        let chunk =
            load_source(&lua, source.as_bytes()).set_name(format!("=adapter/{name}")).call_async::<Table>(());
        let exports = within_budget(&deadline, BUDGET, chunk)
            .await
            .map_err(|e| anyhow::anyhow!("adapter {name} failed to load: {e}"))?;
        let export: Function = exports.get("export_batch").map_err(|_| {
            anyhow::anyhow!("adapter {name} must return {{ export_batch = function(batch) ... end }}")
        })?;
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
        let batch = Array::from_items(items)
            .into_lua_ret(&self.lua, "@neoc/json.Array")
            .map_err(|e| e.to_string())?;
        within_budget(&self.deadline, BUDGET, self.export.call_async::<()>(batch)).await
    }
}

struct Sinks {
    luau: Vec<LuauSink>,
    stdout: bool,
    http: reqwest::Client,
}

impl Sinks {
    async fn reload(&mut self, registry: &dyn AdapterRegistry) -> anyhow::Result<()> {
        let mut luau = Vec::new();
        for script in registry.active("telemetry").await? {
            match LuauSink::load(
                &script.name,
                &script.source,
                script.config,
                script.grants,
                self.http.clone(),
            )
            .await
            {
                Ok(sink) => luau.push(sink),
                Err(error) => {
                    tracing::error!(adapter = %script.name, %error, "telemetry adapter failed to load");
                }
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

/// Reload the sinks and tell the platform view what this node runs.
async fn refresh(sinks: &mut Sinks, registry: &dyn AdapterRegistry, node: &str) {
    if let Err(error) = sinks.reload(registry).await {
        tracing::warn!(%error, "could not load telemetry adapters");
    }
    if let Err(error) = registry.publish(node, serde_json::json!({ "telemetry": sinks.names() })).await {
        tracing::warn!(%error, "could not publish the telemetry adapters");
    }
}

/// Run the telemetry fan-out: batches from the log writer go to every sink (and to stdout when `stdout`); adapter
/// changes in the registry reload them. `node` is this node's name in the platform view.
pub fn start(
    registry: Arc<dyn AdapterRegistry>,
    node: String,
    stdout: bool,
    mut batches: mpsc::Receiver<Vec<Record>>,
) {
    tokio::spawn(async move {
        let mut sinks = Sinks { luau: Vec::new(), stdout, http: http_client() };
        refresh(&mut sinks, registry.as_ref(), &node).await;
        let mut stream = registry.changes().await.ok();
        loop {
            tokio::select! {
                batch = batches.recv() => match batch {
                    Some(records) => sinks.deliver(&records).await,
                    None => break,
                },
                announced = async {
                    match stream.as_mut() {
                        Some(stream) => stream.next().await,
                        None => std::future::pending().await,
                    }
                } => {
                    if announced.is_some() {
                        refresh(&mut sinks, registry.as_ref(), &node).await;
                    }
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_timeout_is_never_a_panic() {
        assert_eq!(request_timeout(Some(f64::NAN)), Duration::from_secs(10));
        assert_eq!(request_timeout(Some(f64::INFINITY)), Duration::from_secs(10));
        assert_eq!(request_timeout(Some(-5.0)), Duration::from_millis(100));
        assert_eq!(request_timeout(Some(1e9)), Duration::from_secs(60));
        assert_eq!(request_timeout(None), Duration::from_secs(10));
    }
}
