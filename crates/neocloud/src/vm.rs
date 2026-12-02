//! One app VM: a neoc Luau engine running one revision of an app, offered the platform's `neocloud:*` modules
//! (see `modules`).
//!
//! The app's entry runs once when the VM loads and registers its handlers (`http.on_request`, `queue.on_message`,
//! `cron.on_schedule`). After that the host calls into the VM, one call at a time (the VM's gate); a node keeps a
//! small pool of VMs per app for concurrency. Handlers keep no state between calls that matters: state lives in the
//! ports, which is what lets any node serve any app.
//!
//! Reference-first: a request reaches the handler as a `Request` handle and a message as a `Message` handle, never
//! as tables.
//!
//! The sandbox (the standard tier):
//! - **modules:** only [`OFFERED`] and `neocloud:*`. No filesystem, processes, raw sockets, host environment,
//!   Docker, keyring or raw database drivers.
//! - **time:** every call has a budget. A busy loop is stopped by Luau's interrupt; a call stuck waiting is
//!   abandoned at the deadline.
//! - **memory:** each VM's heap is capped; an allocation past it raises in the script.

use crate::{
    bundle::Bundle,
    cache::CachePort,
    logs::Logs,
    modules::{self, AppContext, Handlers, Request as RequestHandle, RequestData},
    ports::{KvPort, Message, QueuePort},
    sql::SqlPort,
};
use mlua_ir::IntoLuaRet as _;
use neoc_vm::{
    Life, install_runtime_state, load_source, make_bare_engine,
    mlua::{self, Lua, LuaSerdeExt, Value as LuaValue, VmState},
};
use neoc_vm_lib_json::json::{Array as JsonArray, Object as JsonObject};
use parking_lot::Mutex;
use serde_json::Value;
use std::{
    collections::BTreeMap,
    future::Future,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

/// The neoc library modules a standard-tier app may `require`, besides `neocloud:*`.
pub const OFFERED: &[&str] = &[
    "std:collections", "std:io", "std:path", "std:task", "std:time",
    "lib:base64", "lib:cache", "lib:chrono", "lib:compress", "lib:crypto", "lib:csv", "lib:diff", "lib:hash",
    "lib:hex", "lib:hmac", "lib:html", "lib:http", "lib:ini", "lib:json", "lib:log", "lib:mime", "lib:pkey",
    "lib:random", "lib:regex", "lib:semver", "lib:template", "lib:text", "lib:tracing", "lib:unicode", "lib:url",
    "lib:websocket",
    "vnd:jsonschema", "vnd:quick_xml", "vnd:serde_json", "vnd:serde_yaml", "vnd:toml",
];

/// What the platform modules reach: the ports, the log sink, the limits, and who is serving.
pub struct Platform {
    pub node: String,
    pub kv: Arc<dyn KvPort>,
    pub queue: Arc<dyn QueuePort>,
    pub cache: Arc<dyn CachePort>,
    pub sql: Arc<dyn SqlPort>,
    pub logs: Logs,
    pub call_budget: Duration,
    pub vm_memory_bytes: usize,
    /// Port → active adapter(s), for discovery.
    pub adapters: Value,
}

pub struct Request {
    pub method: String,
    pub path: String,
    pub query: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

pub struct Response {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

#[derive(Debug)]
pub enum CallError {
    /// The app registered no handler for this kind of event.
    NoHandler(&'static str),
    /// App code raised an error (including running out of time or memory).
    Script(String),
}

impl std::error::Error for CallError {}

impl std::fmt::Display for CallError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoHandler(kind) => write!(f, "the app registered no {kind} handler"),
            Self::Script(message) => f.write_str(message),
        }
    }
}

pub struct Vm {
    lua: Lua,
    life: Life,
    ctx: Arc<AppContext>,
    /// The running call's deadline (Unix ms), 0 when idle: read by the interrupt.
    deadline: Arc<AtomicU64>,
    /// One call into the VM at a time.
    gate: tokio::sync::Mutex<()>,
}

impl Drop for Vm {
    fn drop(&mut self) {
        // whatever the app started (tasks, workers, listeners) stops with the VM, and the host lets go of the
        // functions it held, so the engine can be freed
        self.life.shutdown();
        *self.ctx.handlers.lock() = Handlers::default();
    }
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

const BUDGET_EXCEEDED: &str = "time budget exceeded";

/// A sandboxed engine: `allowed` modules only, a heap cap, and an interrupt that enforces `deadline`.
pub fn sandboxed_engine(allowed: &[&str], memory: usize, deadline: &Arc<AtomicU64>) -> anyhow::Result<(Lua, Life)> {
    let lua = make_bare_engine()?;
    let life = Life::new();
    install_runtime_state(&lua, life.clone());
    neoc_vm::modules::install_allowed(&lua, allowed)?;
    lua.set_memory_limit(memory)?;
    let watched = deadline.clone();
    lua.set_interrupt(move |_| {
        let due = watched.load(Ordering::Relaxed);
        if due != 0 && now_ms() > due {
            return Err(mlua::Error::runtime(BUDGET_EXCEEDED));
        }
        Ok(VmState::Continue)
    });
    Ok((lua, life))
}

/// Run `call` under `budget`: the interrupt stops busy script code at the deadline, the timeout abandons a call
/// stuck waiting.
pub async fn within_budget<R>(
    deadline: &AtomicU64,
    budget: Duration,
    call: impl Future<Output = mlua::Result<R>>,
) -> Result<R, String> {
    deadline.store(now_ms() + u64::try_from(budget.as_millis()).unwrap_or(u64::MAX / 2), Ordering::Relaxed);
    let outcome = tokio::time::timeout(budget + Duration::from_millis(250), call).await;
    deadline.store(0, Ordering::Relaxed);
    match outcome {
        Ok(Ok(value)) => Ok(value),
        Ok(Err(error)) => Err(error.to_string()),
        Err(_) => Err(format!("{BUDGET_EXCEEDED} ({} ms)", budget.as_millis())),
    }
}

/// `print` writes to the app's logs.
pub fn route_print(lua: &Lua, write: impl Fn(String) + Send + Sync + 'static) -> mlua::Result<()> {
    lua.globals().set(
        "print",
        lua.create_function(move |_, values: mlua::Variadic<LuaValue>| {
            let line: Vec<String> = values.iter().map(|v| v.to_string().unwrap_or_else(|_| format!("{v:?}"))).collect();
            write(line.join("\t"));
            Ok(())
        })?,
    )
}

impl Vm {
    /// Build the sandboxed engine with the platform modules, then run the app's entry (under the call budget).
    pub async fn load(
        app: &str,
        revision: &str,
        bundle: &Bundle,
        secrets: &BTreeMap<String, String>,
        platform: Arc<Platform>,
    ) -> anyhow::Result<Self> {
        let deadline = Arc::new(AtomicU64::new(0));
        let allowed: Vec<&str> = OFFERED.iter().chain(modules::PLATFORM).copied().collect();
        let (lua, life) = sandboxed_engine(&allowed, platform.vm_memory_bytes, &deadline)?;
        let log = {
            let (logs, app, revision, node) = (platform.logs.clone(), app.to_owned(), revision.to_owned(), platform.node.clone());
            move |level: &str, line: String| logs.write(&app, &revision, &node, level, line)
        };
        let sink = log.clone();
        neoc_vm::modules::lib::log::set_log_sink(&lua, Arc::new(move |level, line| sink(level, line.to_owned())));
        let printer = log.clone();
        route_print(&lua, move |line| printer("info", line))?;
        let mut env = bundle.vars.clone();
        env.extend(secrets.iter().map(|(k, v)| (k.clone(), v.clone())));
        let ctx = Arc::new(AppContext {
            app: app.to_owned(),
            revision: revision.to_owned(),
            platform: platform.clone(),
            handlers: Mutex::new(Handlers::default()),
            env,
        });
        lua.set_app_data(ctx.clone());
        let source = bundle
            .files
            .get(&bundle.entry)
            .ok_or_else(|| anyhow::anyhow!("the bundle has no entry `{}`", bundle.entry))?;
        let vm = Self { lua, life, ctx, deadline, gate: tokio::sync::Mutex::new(()) };
        let entry = load_source(&vm.lua, source.as_bytes()).set_name(format!("={app}/{}", bundle.entry)).exec_async();
        if let Err(error) = within_budget(&vm.deadline, platform.call_budget, entry).await {
            let message = format!("{app}@{revision} failed to load: {error}");
            log("error", message.clone());
            anyhow::bail!(message);
        }
        Ok(vm)
    }

    pub fn used_memory(&self) -> usize {
        self.lua.used_memory()
    }

    /// Is the VM free right now? (A hint for picking a VM from the pool.)
    pub fn is_idle(&self) -> bool {
        self.gate.try_lock().is_ok()
    }

    /// Run a call under the budget, logging a failure to the app's logs.
    async fn run<R>(&self, kind: &str, call: impl Future<Output = mlua::Result<R>>) -> Result<R, CallError> {
        let p = &self.ctx.platform;
        let result = within_budget(&self.deadline, p.call_budget, call).await;
        if let Err(message) = &result {
            p.logs.write(&self.ctx.app, &self.ctx.revision, &p.node, "error", format!("{kind} failed: {message}"));
            // a call that died (out of memory, out of time, an error) leaves what it allocated unreachable: collect it
            // now, so the next call on this VM starts with its full heap instead of meeting the cap
            let _ = self.lua.gc_collect();
        }
        result.map_err(CallError::Script)
    }

    pub async fn handle(&self, request: Request, node: &str) -> Result<Response, CallError> {
        let handler = self.ctx.handlers.lock().request.clone().ok_or(CallError::NoHandler("http"))?;
        let _turn = self.gate.lock().await;
        let script = |error: mlua::Error| CallError::Script(error.to_string());
        let handle = RequestHandle::new(RequestData {
            method: request.method,
            path: request.path,
            query: request.query,
            headers: request.headers,
            body: request.body,
            node: node.to_owned(),
        })
        .into_lua_ret(&self.lua, "neocloud:http.Request")
        .map_err(script)?;
        let out: LuaValue = self.run("request", handler.call_async(handle)).await?;
        response(&self.lua, out).map_err(script)
    }

    pub async fn deliver(&self, message: &Message) -> Result<(), CallError> {
        let handler = self
            .ctx
            .handlers
            .lock()
            .messages
            .get(&message.queue)
            .cloned()
            .ok_or(CallError::NoHandler("queue"))?;
        let _turn = self.gate.lock().await;
        let script = |error: mlua::Error| CallError::Script(error.to_string());
        let handle = modules::Message {
            id: message.id,
            queue: message.queue.clone(),
            attempts: message.attempts,
            body: Arc::new(message.body.clone()),
        }
        .into_lua_ret(&self.lua, "neocloud:queue.Message")
        .map_err(script)?;
        self.run(&format!("message on {}", message.queue), handler.call_async::<()>(handle)).await
    }

    pub async fn schedule(&self, cron: &str, scheduled_time: i64) -> Result<(), CallError> {
        let handler = self.ctx.handlers.lock().schedule.clone().ok_or(CallError::NoHandler("cron"))?;
        let _turn = self.gate.lock().await;
        self.run(&format!("cron {cron}"), handler.call_async::<()>((cron.to_owned(), scheduled_time))).await
    }
}

/// A handler's return value as an HTTP response:
/// - a string: 200, text;
/// - an `http.response(...)`: as given;
/// - a `lib:json` handle: 200, JSON;
/// - a plain table the script built: 200, JSON;
/// - `nil`: 204.
fn response(lua: &Lua, out: LuaValue) -> mlua::Result<Response> {
    let json = |value: &Value| -> mlua::Result<Response> {
        Ok(Response {
            status: 200,
            headers: vec![("content-type".into(), "application/json".into())],
            body: serde_json::to_vec(value).map_err(mlua::Error::external)?,
        })
    };
    let wrong = || mlua::Error::runtime("an http handler returns a string, a lib:json handle, an http.response(...) or nil");
    match out {
        LuaValue::String(text) => Ok(Response {
            status: 200,
            headers: vec![("content-type".into(), "text/plain; charset=utf-8".into())],
            body: text.as_bytes().to_vec(),
        }),
        LuaValue::Nil => Ok(Response { status: 204, headers: vec![], body: vec![] }),
        LuaValue::UserData(data) => {
            if let Ok(made) = data.borrow::<modules::Response>() {
                return Ok(Response { status: made.status, headers: made.headers.clone(), body: made.body.clone() });
            }
            if let Ok(object) = data.borrow::<JsonObject>() {
                return json(&object.value());
            }
            if let Ok(array) = data.borrow::<JsonArray>() {
                return json(&array.value());
            }
            Err(wrong())
        }
        table @ LuaValue::Table(_) => json(&lua.from_value::<Value>(table).map_err(|_| {
            mlua::Error::runtime(
                "a reply table can hold only plain values: return a lib:json handle as it is, or put handles into a \
                 json.object() / json.array() and return that",
            )
        })?),
        _ => Err(wrong()),
    }
}
