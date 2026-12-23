//! One app VM: a neoc Luau engine running one revision of an app, offered the platform's `neocloud:*` modules
//! (see `modules`).
//!
//! The app's entry runs once when the VM loads and registers its handlers (`http.on_request`, `queue.on_message`,
//! `cron.on_schedule`). By default the host calls into the VM one call at a time; a node keeps a
//! small pool of VMs per app for concurrency. Handlers keep no state between calls that matters: state lives in the
//! ports, which is what lets any node serve any app.
//!
//! Reference-first: a request reaches the handler as a `Request` handle and a message as a `Message` handle, never
//! as tables.
//!
//! The sandbox (the standard tier):
//! - **modules:** only the catalog's (`neocloud_domain::apis::OFFERED`: `neocloud:*`, also named `@neocloud/*`, `@neoc/*`,
//!   and the digests of `@lute/crypto`), and of those only what the app declares and has been granted (zero trust: with
//!   no grants an app can `require` nothing). No filesystem, processes, raw sockets or host environment, and no other
//!   `@lute/*` module: the engine is never told to offer one (decision 041). No native module loads: the node no longer installs
//!   them from its `LUA_CPATH`, and an app will carry its own in its `.app.ntar` (NEOC-768; see `native`).
//! - **files:** an app `require`s its own Luau files by name (`require("lib.slug")` is `lib/slug.luau`), through
//!   `package.path` over the app's files in memory (`./` is the app's root): no file system, and no native library (an
//!   app VM has no native loader).
//! - **time:** every call has a budget. A busy loop is stopped by Luau's interrupt; a call stuck waiting is
//!   abandoned at the deadline.
//! - **memory:** each VM's heap is capped; an allocation past it raises in the script.

use crate::{
    modules::{self, AppContext, Handlers, Request as RequestHandle},
    native::NativeModules,
    resources::{self, Resources},
};
use mlua_ir::IntoLuaRet as _;
use neoc_vm::{
    Life, PackageConfig, install_runtime_state,
    lifecycle::{Role, async_function},
    load_source, make_bare_engine,
    mlua::{self, Lua, LuaSerdeExt, Value as LuaValue, VmState},
    resolve::MemorySource,
};
use neoc_vm_lib_json::json::{Array as JsonArray, Object as JsonObject};
use neocloud_domain::{apis, bundle::Bundle};
use neocloud_ports::{AdapterValidator, CachePort, KvPort, Logs, Message, QueuePort, SqlPort};
use parking_lot::Mutex;
use serde_json::Value;
use std::{
    cell::Cell,
    collections::{BTreeMap, BTreeSet},
    future::{Future, poll_fn},
    pin::pin,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};
use tracing::Instrument as _;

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
    /// Checks an uploaded Luau adapter before it is installed.
    pub adapter_validator: Arc<dyn AdapterValidator>,
    /// The native modules this node offers: none until an app carries its own in its `.app.ntar` (NEOC-768).
    pub native: Arc<NativeModules>,
}

/// An HTTP request as the host hands it to the VM; the app sees it as a [`modules::Request`] handle.
#[derive(Debug)]
pub struct HttpRequest {
    pub method: String,
    pub path: String,
    pub query: String,
    pub headers: http::HeaderMap,
    pub body: bytes::Bytes,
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
    // HTTP readers may overlap when enabled by the revision. Other events are exclusive.
    gate: tokio::sync::RwLock<()>,
    concurrent_http: bool,
    owner: usize,
    http_turn: tokio::sync::Mutex<()>,
    http_deadlines: Mutex<BTreeMap<u64, usize>>,
}

// Detached VM work uses the earliest live deadline. Each request overrides it
// while being polled. Dropping a cancelled request also releases its deadline.
struct HttpDeadline<'a> {
    vm: &'a Vm,
    due: u64,
}

impl<'a> HttpDeadline<'a> {
    fn register(vm: &'a Vm, due: u64) -> Self {
        let mut active = vm.http_deadlines.lock();
        *active.entry(due).or_default() += 1;
        vm.deadline.store(active.first_key_value().map_or(due, |(&first, _)| first), Ordering::Relaxed);
        Self { vm, due }
    }
}

impl Drop for HttpDeadline<'_> {
    fn drop(&mut self) {
        let mut active = self.vm.http_deadlines.lock();
        if let Some(count) = active.get_mut(&self.due) {
            *count -= 1;
            if *count == 0 {
                active.remove(&self.due);
            }
        }
        self.vm.deadline.store(active.first_key_value().map_or(0, |(&due, _)| due), Ordering::Relaxed);
    }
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
    u64::try_from(neocloud_ports::now_ms()).unwrap_or(0)
}

const BUDGET_EXCEEDED: &str = "time budget exceeded";

/// A busy HTTP coroutine gives up its Tokio worker at a Luau interrupt point.
/// The request retains its admission slot across scheduling slices and I/O.
const HTTP_SLICE_MS: u64 = 2;

tokio::task_local! {
    static HTTP_SLICE: HttpSlice;
    static HTTP_DEADLINE: (usize, u64);
}

struct HttpSlice {
    end: u64,
    preempted: Cell<bool>,
}

async fn schedule_http<R>(call: impl Future<Output = mlua::Result<R>>) -> mlua::Result<R> {
    let mut call = pin!(call);
    let mut resume_after_preemption = false;
    poll_fn(|cx| {
        let slice = HttpSlice { end: now_ms() + HTTP_SLICE_MS, preempted: Cell::new(false) };
        HTTP_SLICE.sync_scope(slice, || {
            let result = call.as_mut().poll(cx);
            let preempted = HTTP_SLICE.with(|slice| slice.preempted.get());
            // A hook can interrupt mlua between polling an I/O future and yielding its pending
            // marker. The I/O wake and the hook wake can coalesce. Give that pending marker
            // one additional resume, so the I/O future can recheck readiness and register again.
            if resume_after_preemption && !preempted && result.is_pending() {
                cx.waker().wake_by_ref();
            }
            resume_after_preemption = preempted;
            result
        })
    })
    .await
}

fn budget_exceeded(budget: Duration) -> String {
    format!("{BUDGET_EXCEEDED} ({} ms)", budget.as_millis())
}

/// A sandboxed engine whose `package` is `config`'s (the built-in modules it allows, the files and native libraries it
/// reads), a heap cap, and an interrupt that enforces `deadline`.
pub fn sandboxed_engine(
    config: &PackageConfig,
    memory: usize,
    deadline: &Arc<AtomicU64>,
) -> anyhow::Result<(Lua, Life)> {
    let lua = make_bare_engine()?;
    // an app keeps every frame in its error log (optimisation level 1, debug level 1, as before Lute's settings came to
    // `neoc run`): decision 037
    lua.set_compiler(mlua::chunk::Compiler::new().set_type_info_level(1));
    let life = Life::new();
    install_runtime_state(&lua, life.clone())?;
    neoc_vm::package::install(&lua, config)?;
    lua.set_memory_limit(memory)?;
    let watched = deadline.clone();
    let owner = lua.current_thread().state().addr();
    lua.set_interrupt(move |lua| {
        let due = HTTP_DEADLINE
            .try_with(|&(vm, due)| (vm == owner).then_some(due))
            .ok()
            .flatten()
            .unwrap_or_else(|| watched.load(Ordering::Relaxed));
        if due == 0 {
            return Ok(VmState::Continue);
        }
        let now = now_ms();
        if now > due {
            return Err(mlua::Error::runtime(BUDGET_EXCEEDED));
        }
        if HTTP_SLICE.try_with(|slice| now >= slice.end).unwrap_or(false)
            && lua.current_thread().state().addr() == owner
        {
            // mlua reports the implicit handler coroutine's host owner here.
            // A script-owned coroutine must keep its own resume/yield protocol.
            HTTP_SLICE.with(|slice| slice.preempted.set(true));
            return Ok(VmState::Yield);
        }
        Ok(VmState::Continue)
    });
    Ok((lua, life))
}

/// What the app's `require` makes of a name, before the engine sees it.
enum Required {
    /// A resource URI (`kv://notes`): the resource loader's.
    Resource,
    /// `@lute/crypto`, granted: the app-safe view of it (see [`digest_only`]).
    LuteCrypto,
    /// Anything else, under the name the engine loads it by (`@neocloud/http` is `neocloud:http`).
    Module(String),
}

/// The one `@lute/` module that is on offer, as apps are granted it.
const LUTE_CRYPTO_MODULE: &str = "@lute/crypto";

/// Where a VM keeps its `@lute/crypto` view.
const LUTE_CRYPTO: &str = "neocloud:lute-crypto";

/// `@lute/crypto` as an app gets it: `digest` and `hash` and nothing else, in a read-only table. The rest of Lute's
/// module is `password.hash`, Argon2id at libsodium's sensitive cost (1 GiB and four passes in native code, outside the
/// VM's memory limit and its time budget), and `secretbox`, which `@neoc/crypto` already serves (decision 041).
fn digest_only(lua: &Lua) -> mlua::Result<mlua::Table> {
    let full = neoc_vm::lute::module("crypto")
        .ok_or_else(|| mlua::Error::runtime("@lute/crypto isn't linked into this node"))
        .and_then(|module| (module.open)(lua))?;
    let safe = lua.create_table()?;
    for name in ["digest", "hash"] {
        safe.raw_set(name, full.raw_get::<mlua::Value>(name)?)?;
    }
    safe.set_readonly(true);
    Ok(safe)
}

/// What the app's `require` accepts of a name, for `granted` (the offered modules the app has been granted): the module
/// it is, or why it isn't one. The name is made canonical once (`apis::canonical`: the scope in any case, `@neocloud/http`
/// as `neocloud:http`), and every decision below is made on that one name, so no spelling escapes the grant:
///
/// - a name under `@neocloud/` that is no platform module, and an `@lute/` name that is not on offer, are refused;
/// - an offered module the app hasn't been granted says what to do about it, instead of "unknown module";
/// - `@lute/crypto`, and only when granted, is the app-safe digests, never Lute's whole module.
fn check_required(app: &str, granted: &BTreeSet<String>, written: &str) -> mlua::Result<Required> {
    // as the app wrote it, but with `@neoc`'s scope as Luau reads it, for the message
    let shown = neoc_vm::modules::canonical(written);
    let name = apis::canonical(written);
    if name.contains("://") {
        return Ok(Required::Resource);
    }
    if apis::in_platform_scope(&name) {
        let platform: Vec<&str> =
            apis::OFFERED.iter().filter_map(|offered| offered.name.strip_prefix("neocloud:")).collect();
        return Err(mlua::Error::runtime(format!(
            "{shown} isn't a module NeoCloud provides: the platform modules are {}",
            platform.iter().map(|module| format!("@neocloud/{module}")).collect::<Vec<_>>().join(", ")
        )));
    }
    if apis::in_lute_scope(&name) && !apis::is_offered(&name) {
        return Err(mlua::Error::runtime(format!("{shown} isn't a module NeoCloud offers to apps")));
    }
    if apis::is_offered(&name) && !granted.contains(name.as_ref()) {
        return Err(mlua::Error::runtime(format!(
            "{shown} isn't granted to {app}: declare it in neocloud.json \"apis\" and grant it (console: Environment)"
        )));
    }
    // reached only by a name that is offered and granted: Lute's crypto is the one `@lute/` module that is
    if name == LUTE_CRYPTO_MODULE {
        return Ok(Required::LuteCrypto);
    }
    Ok(Required::Module(name.into_owned()))
}

/// Wrap `require` so that [`check_required`] answers first, and `@lute/crypto` is its app-safe view.
fn explain_ungranted(lua: &Lua, app: &str, granted: &[&str]) -> mlua::Result<()> {
    let require: mlua::Function = lua.globals().get("require")?;
    let (app, granted): (String, BTreeSet<String>) =
        (app.to_owned(), granted.iter().map(|name| (*name).to_owned()).collect());
    let check = lua.create_function(move |lua, written: String| {
        Ok(match check_required(&app, &granted, &written)? {
            Required::Resource => (1, mlua::Value::Nil),
            Required::LuteCrypto => {
                // one table per VM, so every `require` of it is the same value
                let table =
                    if let Some(table) = lua.named_registry_value::<Option<mlua::Table>>(LUTE_CRYPTO)? {
                        table
                    } else {
                        let table = digest_only(lua)?;
                        lua.set_named_registry_value(LUTE_CRYPTO, &table)?;
                        table
                    };
                (2, mlua::Value::Table(table))
            }
            Required::Module(name) => (0, mlua::Value::String(lua.create_string(name)?)),
        })
    })?;
    let resource = async_function(lua, Role::Vm, |lua, name: String| async move {
        resources::require(&lua, modules::context(&lua)?, &name).await
    })?;
    let wrap = lua
        .load(
            r"
        local check, module, resource = ...
        return function(name)
            local kind, found = check(name)
            if kind == 1 then return resource(name) end
            if kind == 2 then return found end
            return module(found)
        end
    ",
        )
        .set_name("=NeoCloud require")
        .into_function()?;
    lua.globals().set("require", wrap.call::<mlua::Function>((check, require, resource))?)
}

/// What an app's `require` offers: the built-in modules it is granted (`allowed`) and its own files from the bundle. No
/// native loader: no native library loads in an app VM (see `native`).
fn app_package(bundle: &Bundle, allowed: &[&str]) -> PackageConfig {
    let files = bundle.files.iter().map(|(path, text)| (path.clone(), text.clone().into_bytes()));
    PackageConfig::default().allowing(allowed).reading(Arc::new(MemorySource::new(files)))
}

/// Run `call` under `budget`: the interrupt stops busy script code at the deadline, the timeout abandons a call
/// stuck waiting.
pub async fn within_budget<R>(
    deadline: &AtomicU64,
    budget: Duration,
    call: impl Future<Output = mlua::Result<R>>,
) -> Result<R, String> {
    deadline.store(now_ms() + u64::try_from(budget.as_millis()).unwrap_or(u64::MAX / 2), Ordering::Relaxed);
    let result = timed_call(budget, call).await;
    deadline.store(0, Ordering::Relaxed);
    result
}

async fn timed_call<R>(budget: Duration, call: impl Future<Output = mlua::Result<R>>) -> Result<R, String> {
    let outcome = tokio::time::timeout(budget + Duration::from_millis(250), call).await;
    match outcome {
        Ok(Ok(value)) => Ok(value),
        // the interrupt and the timeout both end in the same message, with the budget that was exceeded
        Ok(Err(error)) if error.to_string().contains(BUDGET_EXCEEDED) => Err(budget_exceeded(budget)),
        Ok(Err(error)) => Err(error.to_string()),
        Err(_) => Err(budget_exceeded(budget)),
    }
}

/// `print` writes to the app's logs.
pub fn route_print(lua: &Lua, write: impl Fn(String) + Send + Sync + 'static) -> mlua::Result<()> {
    lua.globals().set(
        "print",
        lua.create_function(move |_, values: mlua::Variadic<LuaValue>| {
            let line: Vec<String> =
                values.iter().map(|v| v.to_string().unwrap_or_else(|_| format!("{v:?}"))).collect();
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
        resources: Resources,
        secrets: &BTreeMap<String, String>,
        bindings: neocloud_domain::bindings::Table,
        granted: &BTreeSet<String>,
        platform: Arc<Platform>,
    ) -> anyhow::Result<Self> {
        let bundle = resources.bundle.clone();
        let sealed = resources.carried.is_some();
        // no native module loads on a node until the `.app.ntar` carries it (NEOC-768): an app granted one can't run
        let missing: Vec<&String> = crate::ntar::uncarried(
            resources.carried.as_deref(),
            platform.native.missing(bundle.apis.iter().filter(|module| granted.contains(*module))),
        );
        if !missing.is_empty() {
            let names = missing.iter().map(|m| m.as_str()).collect::<Vec<_>>().join(", ");
            let message = format!(
                "{app}@{revision} can't load on node {}: native module {names} is granted, and {}",
                platform.node,
                crate::native::NOT_YET
            );
            platform.logs.write(app, revision, &platform.node, "error", message.clone());
            anyhow::bail!(message);
        }
        let deadline = Arc::new(AtomicU64::new(0));
        let allowed: Vec<&str> =
            apis::OFFERED.iter().map(|offered| offered.name).filter(|name| granted.contains(*name)).collect();
        // the engine is never told to offer an `@lute/*` module: the app's `require` serves the app-safe view of the
        // one granted itself (`check_required`), so no other spelling of a name reaches Lute's whole module
        let engine_allowed: Vec<&str> =
            allowed.iter().copied().filter(|name| !apis::in_lute_scope(name)).collect();
        let package = match &resources.carried {
            Some(carried) => carried.package(neocloud_domain::app::bare(app), &engine_allowed, granted),
            None => app_package(&bundle, &engine_allowed),
        };
        let (lua, life) = sandboxed_engine(&package, platform.vm_memory_bytes, &deadline)?;
        crate::ntar::install_require(&lua, resources.carried.is_some())?;
        // the refusal is shown to the app, which never sees its namespace (decision 043)
        explain_ungranted(&lua, neocloud_domain::app::bare(app), &allowed)?;
        crate::ntar::route_paths(&lua, sealed)?;
        let log = {
            let (logs, app, revision, node) =
                (platform.logs.clone(), app.to_owned(), revision.to_owned(), platform.node.clone());
            move |level: &str, line: String| logs.write(&app, &revision, &node, level, line)
        };
        let sink = log.clone();
        neoc_vm::modules::lib::log::set_log_sink(
            &lua,
            Arc::new(move |level, line| sink(level, line.to_owned())),
        );
        let printer = log.clone();
        route_print(&lua, move |line| printer("info", line))?;
        let mut env = bundle.vars.clone();
        env.extend(secrets.iter().map(|(k, v)| (k.clone(), v.clone())));
        let ctx = Arc::new(AppContext {
            app: app.to_owned(),
            revision: revision.to_owned(),
            platform: platform.clone(),
            handlers: Mutex::new(Handlers::default()),
            bindings,
            resources,
            env,
        });
        lua.set_app_data(ctx.clone());
        let source = bundle
            .files
            .get(&bundle.entry)
            .ok_or_else(|| anyhow::anyhow!("the bundle has no entry `{}`", bundle.entry))?;
        let readers = bundle.http_concurrency.unwrap_or(1);
        let owner = lua.current_thread().state().addr();
        let vm = Self {
            owner,
            lua,
            life,
            ctx,
            deadline,
            gate: tokio::sync::RwLock::with_max_readers((), u32::from(readers)),
            concurrent_http: readers > 1,
            http_turn: tokio::sync::Mutex::new(()),
            http_deadlines: Mutex::new(BTreeMap::new()),
        };
        let entry = async {
            let entry = load_source(&vm.lua, source.as_bytes())
                .set_name(crate::ntar::entry_chunk(&bundle.entry, sealed));
            if bundle.exports.is_empty() {
                return entry.exec_async().await;
            }
            let LuaValue::Table(returned) = entry.eval_async::<LuaValue>().await? else {
                return Err(mlua::Error::runtime(
                    "the app entry must return a table of its declared exports",
                ));
            };
            let mut handlers = vm.ctx.handlers.lock();
            for name in bundle.exports.keys() {
                let function = returned.raw_get::<mlua::Function>(name.as_str()).map_err(|_| {
                    mlua::Error::runtime(format!("the app entry must return a function named {name}"))
                })?;
                handlers.exports.insert(name.clone(), function);
            }
            Ok(())
        };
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
        self.gate.try_write().is_ok()
    }

    /// An HTTP request can run here while another request awaits I/O.
    pub fn has_http_capacity(&self) -> bool {
        self.gate.try_read().is_ok()
    }

    /// Run a call under the budget, logging a failure to the app's logs.
    async fn run<R>(&self, kind: &str, call: impl Future<Output = mlua::Result<R>>) -> Result<R, CallError> {
        let p = &self.ctx.platform;
        let result = within_budget(&self.deadline, p.call_budget, call).await;
        self.finish_call(kind, result)
    }

    fn finish_call<R>(&self, kind: &str, result: Result<R, String>) -> Result<R, CallError> {
        if let Err(message) = &result {
            self.ctx.platform.logs.write(
                &self.ctx.app,
                &self.ctx.revision,
                &self.ctx.platform.node,
                "error",
                format!("{kind} failed: {message}"),
            );
            // a call that died (out of memory, out of time, an error) leaves what it allocated unreachable: collect it
            // now, so the next call on this VM starts with its full heap instead of meeting the cap
            let _ = self.lua.gc_collect();
        }
        result.map_err(CallError::Script)
    }

    pub async fn handle(&self, request: HttpRequest, node: &str) -> Result<Response, CallError> {
        let _admitted =
            self.gate.read().instrument(tracing::trace_span!(target: "neoc_perf", "vm.admission")).await;
        let handler = self.ctx.handlers.lock().request.clone().ok_or(CallError::NoHandler("http"))?;
        if !self.concurrent_http {
            return self.run("request", self.http_response(&handler, request, node)).await;
        }
        let budget = self.ctx.platform.call_budget;
        let due = now_ms().saturating_add(u64::try_from(budget.as_millis()).unwrap_or(u64::MAX));
        let _registered = HttpDeadline::register(self, due);
        let mut response = pin!(self.http_response(&handler, request, node));
        let mut turn = pin!(self.http_turn.lock());
        // Acquire asynchronously on every resume. An upstream wait releases the turn,
        // and two Tokio workers never block each other trying to resume this VM.
        let request_span = tracing::Span::current();
        let measure_turns = request_span.has_field("vm.turn_wait_us");
        let mut waiting = None::<std::time::Instant>;
        let mut wait_time = Duration::ZERO;
        let mut contentions = 0_u64;
        let call = poll_fn(|cx| {
            let std::task::Poll::Ready(guard) = turn.as_mut().poll(cx) else {
                if measure_turns && waiting.is_none() {
                    waiting = Some(std::time::Instant::now());
                    contentions += 1;
                }
                return std::task::Poll::Pending;
            };
            if let Some(start) = waiting.take() {
                wait_time += start.elapsed();
            }
            turn.set(self.http_turn.lock());
            let result = HTTP_DEADLINE.sync_scope((self.owner, due), || response.as_mut().poll(cx));
            drop(guard);
            result
        });
        let result = timed_call(budget, call).await;
        if measure_turns {
            if let Some(start) = waiting {
                wait_time += start.elapsed();
            }
            request_span.record("vm.turn_wait_us", u64::try_from(wait_time.as_micros()).unwrap_or(u64::MAX));
            request_span.record("vm.contended_turns", contentions);
        }
        self.finish_call("request", result)
    }

    #[tracing::instrument(target = "neoc_perf", level = "trace", name = "vm.handler", skip_all)]
    async fn http_response(
        &self,
        handler: &mlua::Function,
        request: HttpRequest,
        node: &str,
    ) -> mlua::Result<Response> {
        let handle =
            RequestHandle::new(request, node.to_owned()).into_lua_ret(&self.lua, "neocloud:http.Request")?;
        let out: LuaValue = schedule_http(handler.call_async(handle)).await?;
        response(&self.lua, out)
    }

    pub async fn invoke(&self, name: &str, args: Vec<Value>) -> Result<Vec<Value>, CallError> {
        let _turn = self.gate.write().await;
        let function =
            self.ctx.handlers.lock().exports.get(name).cloned().ok_or(CallError::NoHandler("IPC"))?;

        self.run(&format!("export {name}"), async {
            let args = resources::decode(&self.lua, args)?;
            let returned = function.call_async(args).await?;
            resources::encode(&self.lua, returned)
        })
        .await
    }

    pub async fn deliver(&self, message: &Message) -> Result<(), CallError> {
        let _turn = self.gate.write().await;
        let handler = self
            .ctx
            .handlers
            .lock()
            .messages
            .get(&message.queue)
            .cloned()
            .ok_or(CallError::NoHandler("queue"))?;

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
        let _turn = self.gate.write().await;
        let handler = self.ctx.handlers.lock().schedule.clone().ok_or(CallError::NoHandler("cron"))?;

        self.run(&format!("cron {cron}"), handler.call_async::<()>((cron.to_owned(), scheduled_time))).await
    }
}

/// A handler's return value as an HTTP response:
/// - a string: 200, text;
/// - an `http.response(...)`: as given;
/// - a `@neoc/json` handle: 200, JSON;
/// - a plain table the script built: 200, JSON;
/// - `nil`: 204.
fn response(lua: &Lua, out: LuaValue) -> mlua::Result<Response> {
    let json = |body: serde_json::Result<Vec<u8>>| -> mlua::Result<Response> {
        Ok(Response {
            status: 200,
            headers: vec![("content-type".into(), "application/json".into())],
            body: body.map_err(mlua::Error::external)?,
        })
    };
    let wrong = || {
        mlua::Error::runtime(
            "an http handler returns a string, a @neoc/json handle, an http.response(...) or nil",
        )
    };
    match out {
        LuaValue::String(text) => Ok(Response {
            status: 200,
            headers: vec![("content-type".into(), "text/plain; charset=utf-8".into())],
            body: text.as_bytes().to_vec(),
        }),
        LuaValue::Nil => Ok(Response { status: 204, headers: vec![], body: vec![] }),
        LuaValue::UserData(data) => {
            if let Ok(made) = data.borrow::<modules::Response>() {
                return Ok(Response {
                    status: made.status,
                    headers: made.headers.clone(),
                    body: made.body.clone(),
                });
            }
            if let Ok(object) = data.borrow::<JsonObject>() {
                return json(object.to_json_bytes());
            }
            if let Ok(array) = data.borrow::<JsonArray>() {
                return json(array.to_json_bytes());
            }
            Err(wrong())
        }
        table @ LuaValue::Table(_) => {
            let value = lua.from_value::<Value>(table).map_err(|_| {
                mlua::Error::runtime(
                    "a reply table can hold only plain values: return a @neoc/json handle as it is, or put handles into a \
                     json.object() / json.array() and return that",
                )
            })?;
            json(serde_json::to_vec(&value))
        }
        _ => Err(wrong()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_busy_http_handler_lets_another_task_run_before_it_returns() {
        use std::sync::atomic::AtomicBool;

        let deadline = Arc::new(AtomicU64::new(0));
        let (lua, _life) = sandboxed_engine(&PackageConfig::default(), 8 << 20, &deadline).unwrap();
        let progressed = Arc::new(AtomicBool::new(false));
        let watched = progressed.clone();
        let ready = lua.create_function(move |_, ()| Ok(watched.load(Ordering::Relaxed))).unwrap();
        let handler = lua
            .load("local ready = ...; while not ready() do end; return 'complete'")
            .into_function()
            .unwrap();
        let (result, ()) = tokio::join!(
            biased;
            within_budget(
                &deadline,
                Duration::from_millis(100),
                schedule_http(handler.call_async::<String>(ready)),
            ),
            async { progressed.store(true, Ordering::Relaxed) },
        );
        assert_eq!(result.unwrap(), "complete");
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn a_busy_http_handler_yields_after_an_async_binding() {
        use tokio::sync::Notify;

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let listening = Arc::new(Notify::new());
        let ready_to_accept = listening.clone();
        let peer = tokio::spawn(async move {
            ready_to_accept.notify_one();
            listener.accept().await.unwrap();
        });
        listening.notified().await;
        let started = Arc::new(Notify::new());
        let reached_loop = started.clone();
        let busy = tokio::spawn(async move {
            let deadline = Arc::new(AtomicU64::new(0));
            let (lua, _life) = sandboxed_engine(&PackageConfig::default(), 8 << 20, &deadline).unwrap();
            let pause = async_function(&lua, Role::Wait, |_, ()| async {
                tokio::time::sleep(Duration::from_millis(5)).await;
                Ok(())
            })
            .unwrap();
            let signal = lua
                .create_function(move |_, ()| {
                    reached_loop.notify_one();
                    Ok(())
                })
                .unwrap();
            let handler = lua
                .load("local pause, signal = ...; pause(); signal(); while true do end")
                .into_function()
                .unwrap();
            within_budget(
                &deadline,
                Duration::from_millis(500),
                schedule_http(handler.call_async::<()>((pause, signal))),
            )
            .await
        });

        tokio::time::timeout(Duration::from_secs(1), started.notified()).await.unwrap();
        std::thread::sleep(Duration::from_millis(30));
        let _connection = std::net::TcpStream::connect(address).unwrap();
        tokio::time::timeout(Duration::from_secs(1), peer).await.unwrap().unwrap();
        assert!(
            !busy.is_finished(),
            "Tokio accepted a second connection only after the HTTP handler stopped"
        );
        assert!(busy.await.unwrap().unwrap_err().contains(BUDGET_EXCEEDED));
    }

    #[test]
    fn an_io_wake_at_the_end_of_a_cpu_slice_is_delivered_once() {
        use std::sync::atomic::AtomicBool;
        use std::task::{Context, Poll, Wake, Waker};

        // Like Tokio, the executor schedules one poll for any number of wakes before it runs.
        struct Runnable(AtomicBool);
        impl Wake for Runnable {
            fn wake(self: Arc<Self>) {
                self.0.store(true, Ordering::SeqCst);
            }
            fn wake_by_ref(self: &Arc<Self>) {
                self.0.store(true, Ordering::SeqCst);
            }
        }

        for immediately_ready in [true, false] {
            let deadline = Arc::new(AtomicU64::new(now_ms() + 10_000));
            let (lua, _life) = sandboxed_engine(&PackageConfig::default(), 8 << 20, &deadline).unwrap();
            let ready = Arc::new(AtomicBool::new(immediately_ready));
            let registered = Arc::new(Mutex::new(None::<Waker>));
            let wait = async_function(&lua, Role::Wait, {
                let ready = ready.clone();
                let registered = registered.clone();
                move |_, ()| {
                    let (ready, registered) = (ready.clone(), registered.clone());
                    let mut first = true;
                    poll_fn(move |cx| {
                        *registered.lock() = Some(cx.waker().clone());
                        if std::mem::take(&mut first) {
                            // The hook will preempt mlua between this first poll and yielding its pending marker.
                            std::thread::sleep(Duration::from_millis(HTTP_SLICE_MS + 2));
                            if immediately_ready {
                                cx.waker().wake_by_ref();
                            }
                        } else if ready.load(Ordering::SeqCst) {
                            return Poll::Ready(Ok(42));
                        }
                        Poll::Pending
                    })
                }
            })
            .unwrap();
            let handler = lua.load("local wait = ...; return wait()").into_function().unwrap();
            let mut call = pin!(schedule_http(handler.call_async::<i32>(wait)));
            let runnable = Arc::new(Runnable(AtomicBool::new(true)));
            let waker = Waker::from(runnable.clone());
            let mut parked = false;
            for turn in 0..16 {
                if !runnable.0.swap(false, Ordering::SeqCst) {
                    assert!(!immediately_ready && !parked, "ready I/O lost its wake");
                    parked = true;
                    ready.store(true, Ordering::SeqCst);
                    registered.lock().as_ref().unwrap().wake_by_ref();
                    continue;
                }
                if let Poll::Ready(result) = call.as_mut().poll(&mut Context::from_waker(&waker)) {
                    assert_eq!(result.unwrap(), 42);
                    break;
                }
                assert!(turn < 15, "an idle I/O wait kept scheduling itself");
            }
            assert_eq!(parked, !immediately_ready);
        }
    }

    #[tokio::test]
    async fn a_nested_coroutine_yields_only_its_own_values_to_the_script() {
        let deadline = Arc::new(AtomicU64::new(0));
        let (lua, _life) = sandboxed_engine(&PackageConfig::default(), 8 << 20, &deadline).unwrap();
        let block_briefly = lua
            .create_function(|_, ()| {
                std::thread::sleep(Duration::from_millis(10));
                Ok(())
            })
            .unwrap();
        let handler = lua
            .load(
                r#"
                local block = ...
                local child = coroutine.create(function()
                    block()
                    coroutine.yield("child-yield")
                    return "child-return"
                end)
                local ok, first = coroutine.resume(child)
                assert(ok and first == "child-yield", tostring(first))
                local finished, second = coroutine.resume(child)
                assert(finished and second == "child-return", tostring(second))
                return second
                "#,
            )
            .into_function()
            .unwrap();
        let result = within_budget(
            &deadline,
            Duration::from_millis(100),
            schedule_http(handler.call_async::<String>(block_briefly)),
        )
        .await;
        assert_eq!(result.unwrap(), "child-return");
    }

    #[test]
    fn the_sandbox_implements_exactly_the_platform_modules_the_domain_catalogs() {
        let implemented: BTreeSet<&str> = modules::PLATFORM.iter().copied().collect();
        let catalog: BTreeSet<&str> =
            apis::OFFERED.iter().map(|o| o.name).filter(|name| apis::kind(name) == "platform").collect();
        assert_eq!(implemented, catalog);
    }

    fn granted(names: &[&str]) -> BTreeSet<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    #[test]
    fn a_name_is_checked_as_it_loads_and_lutes_crypto_is_only_the_digests() {
        let all = granted(&["neocloud:http", "@neoc/json", "@lute/crypto"]);
        let name = |written: &str| match check_required("app", &all, written) {
            Ok(Required::Module(name)) => format!("module {name}"),
            Ok(Required::LuteCrypto) => "crypto".to_owned(),
            Ok(Required::Resource) => "resource".to_owned(),
            Err(error) => error.to_string(),
        };
        // the alias of a platform module loads the module under its held name, in any case
        assert_eq!(name("@neocloud/http"), "module neocloud:http");
        assert_eq!(name("@NeoCloud/http"), "module neocloud:http");
        assert_eq!(name("neocloud:http"), "module neocloud:http");
        assert_eq!(name("@NEOC/json"), "module @neoc/json");
        assert_eq!(name("kv://notes"), "resource");
        // Lute's crypto, in any case of the alias, is the app-safe view; every other spelling is refused
        assert_eq!((name("@lute/crypto"), name("@LUTE/crypto")), ("crypto".to_owned(), "crypto".to_owned()));
        for refused in
            ["@lute/crypto/", "@lute//crypto", "@lute/crypto/init", "@lute/process", "@lute/net/client"]
        {
            assert!(
                name(refused).contains(&format!("{refused} isn't a module NeoCloud offers to apps")),
                "{refused}"
            );
        }
        // a name under @neocloud/ that is no platform module says which are
        let unknown = name("@neocloud/nope");
        assert!(unknown.contains("@neocloud/nope isn't a module NeoCloud provides"), "{unknown}");
        assert!(unknown.contains("@neocloud/http") && unknown.contains("@neocloud/node"), "{unknown}");
        // not granted: the refusal names the module as the app wrote it, and says how to grant it
        let nothing = granted(&[]);
        for written in ["@lute/crypto", "@neocloud/http", "neocloud:http", "@neoc/json"] {
            let error =
                check_required("notes", &nothing, written).err().map_or_else(String::new, |e| e.to_string());
            assert!(
                error.contains(&format!(
                    "{written} isn't granted to notes: declare it in neocloud.json \"apis\" and grant it"
                )),
                "{written}: {error}"
            );
        }
        // an app granted one platform module is not granted the others through the alias
        let http = granted(&["neocloud:http"]);
        assert!(check_required("notes", &http, "@neocloud/kv").is_err());
        assert!(check_required("notes", &http, "@neocloud/http").is_ok());
    }

    /// Every way of writing `text` with its letters in either case, `@neocloud/` as `@NeOcLoUd/` and the rest.
    fn every_case(text: &str) -> Vec<String> {
        let letters: Vec<usize> =
            text.char_indices().filter(|(_, c)| c.is_ascii_alphabetic()).map(|(i, _)| i).collect();
        (0..1_u32 << letters.len())
            .map(|bits| {
                let mut written = text.to_owned().into_bytes();
                for (n, at) in letters.iter().enumerate() {
                    if bits >> n & 1 == 1 {
                        written[*at] = written[*at].to_ascii_uppercase();
                    }
                }
                String::from_utf8(written).unwrap_or_default()
            })
            .collect()
    }

    #[test]
    fn no_spelling_of_an_offered_module_is_served_without_its_grant() {
        // the scope of every offered module's name in every case (the module's own name as it is, which Luau keeps), and
        // the platform modules by both names: with nothing granted each is refused, and says it isn't granted; granted,
        // each is served, and Lute's crypto only as the digests
        let nothing = granted(&[]);
        let mut visited = BTreeSet::new();
        for offered in apis::OFFERED {
            let (scope, module) = match offered.name.split_once('/') {
                Some((scope, module)) => (format!("{scope}/"), module),
                None => ("@neocloud/".to_owned(), offered.name.trim_start_matches("neocloud:")),
            };
            for written in every_case(&scope).into_iter().map(|scope| format!("{scope}{module}")) {
                let refused = check_required("app", &nothing, &written)
                    .err()
                    .map_or_else(|| format!("{written} was served with no grant"), |error| error.to_string());
                // named as Luau loads it: `@NEOC/time` is shown as `@neoc/time`
                let shown = neoc_vm::modules::canonical(&written);
                assert!(refused.contains(&format!("{shown} isn't granted to app")), "{refused}");
                visited.insert(offered.name);
                let only = granted(&[offered.name]);
                match check_required("app", &only, &written) {
                    Ok(Required::LuteCrypto) => assert_eq!(offered.name, "@lute/crypto", "{written}"),
                    Ok(Required::Module(held)) => assert_eq!(held, offered.name, "{written}"),
                    Ok(Required::Resource) | Err(_) => {
                        panic!("{written} is not served to an app granted {}", offered.name)
                    }
                }
                // granted something else, it is still refused
                let another =
                    granted(&[if offered.name == "@lute/crypto" { "@neoc/json" } else { "@lute/crypto" }]);
                assert!(check_required("app", &another, &written).is_err(), "{written}");
            }
        }
        // every module the catalog offers was checked, whatever the catalog holds
        assert_eq!(visited, apis::OFFERED.iter().map(|offered| offered.name).collect::<BTreeSet<_>>());
        // and a scope in any case with the module's own name in another case is no module on offer
        for written in every_case("@lute/").into_iter().map(|scope| format!("{scope}Crypto")) {
            assert!(check_required("app", &granted(&["@lute/crypto"]), &written).is_err(), "{written}");
        }
    }

    #[test]
    fn the_view_of_lutes_crypto_has_digest_and_hash_and_is_read_only() {
        let lua = Lua::new();
        let safe = digest_only(&lua).unwrap();
        assert!(safe.is_readonly());
        let kinds: Vec<String> = ["digest", "hash", "secretbox", "password"]
            .iter()
            .map(|field| safe.raw_get::<mlua::Value>(*field).unwrap().type_name().to_owned())
            .collect();
        assert_eq!(kinds, ["function", "table", "nil", "nil"]);
        lua.globals().set("crypto", safe).unwrap();
        let hex: String = lua
            .load(r#"local b = crypto.digest(crypto.hash.sha256, "abc") local o = {} for i = 0, buffer.len(b) - 1 do o[#o+1] = string.format("%02x", buffer.readu8(b, i)) end return table.concat(o)"#)
            .eval()
            .unwrap();
        assert_eq!(hex, "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert!(lua.load("crypto.password = {}").exec().is_err());
    }

    #[test]
    fn only_granted_modules_can_be_required_and_the_refusal_says_what_to_do() {
        let config = PackageConfig::default().allowing(&["@neoc/json", "@neoc/time"]);
        let (lua, _life) = sandboxed_engine(&config, 64 << 20, &Arc::new(AtomicU64::new(0))).unwrap();
        explain_ungranted(&lua, "notes", &["@neoc/json"]).unwrap();
        assert!(lua.load(r#"return require("@neoc/json")"#).eval::<mlua::Table>().is_ok());
        let refused =
            lua.load(r#"return require("@neoc/time")"#).eval::<mlua::Table>().unwrap_err().to_string();
        assert!(
            refused.contains(r#"@neoc/time isn't granted to notes: declare it in neocloud.json "apis" and grant it (console: Environment)"#),
            "{refused}"
        );
        // the scope in another case is the same module, granted or not, as Luau loads it
        assert!(lua.load(r#"return require("@NEOC/json") == require("@neoc/json")"#).eval::<bool>().unwrap());
        let refused =
            lua.load(r#"return require("@Neoc/time")"#).eval::<mlua::Table>().unwrap_err().to_string();
        assert!(refused.contains("@neoc/time isn't granted to notes"), "{refused}");
        let never =
            lua.load(r#"return require("@neoc/compile")"#).eval::<mlua::Table>().unwrap_err().to_string();
        assert!(never.contains(r#"unknown module "@neoc/compile""#), "{never}");
        let nothing = lua.load("return 1 + 1").eval::<i32>().unwrap();
        assert_eq!(nothing, 2, "pure Luau needs no grant");
    }

    fn bundle(json: &str) -> Bundle {
        serde_json::from_str(json).unwrap()
    }

    fn run(bundle: &Bundle, main: &str) -> mlua::Result<String> {
        let config = PackageConfig { lua_path: Some(";;".to_owned()), ..app_package(bundle, &[]) };
        let (lua, _life) = sandboxed_engine(&config, 64 << 20, &Arc::new(AtomicU64::new(0))).unwrap();
        lua.load(main).set_name("main.luau").eval::<String>()
    }

    /// An app's error keeps the frame of a local function called once, which Lute's compiler settings would inline: its
    /// error log names every function on the way to the failing line (decision 037).
    #[test]
    fn an_apps_error_keeps_the_frame_of_every_local_function() {
        let app = bundle(r#"{"files":{}}"#);
        let script = "local function check(x)\n  error('bad ' .. x)\nend\nlocal function handle(x)\n  check(x)\n  \
                      return 'ok'\nend\nreturn handle(1)";
        let failed = run(&app, script).unwrap_err().to_string();
        assert!(failed.contains("main.luau\"]:2: in function 'check'"), "{failed}");
        assert!(failed.contains("main.luau\"]:5: in function 'handle'"), "{failed}");
    }

    #[test]
    fn an_app_requires_its_neighbours_by_name_with_dots_as_folders_and_no_special_folder() {
        let files = r#""files":{"util.luau":"return 'util'","lib/mathx.luau":"return 'mathx ' .. require('util')","vendor/v.luau":"return 'v'","lib/pkg/init.luau":"return 'pkg'","old.lua":"return 'old'"}"#;
        let app = bundle(&format!("{{{files}}}"));
        assert_eq!(
            run(
                &app,
                "return require('util') .. require('lib.mathx') .. require('lib.pkg') .. require('old')"
            )
            .unwrap(),
            "utilmathx utilpkgold"
        );
        // `lib/` is a folder like any other: its files are not found by their bare names
        assert!(
            run(&app, "return require('mathx')")
                .unwrap_err()
                .to_string()
                .contains("module 'mathx' not found")
        );
        // and the app may point `package.path` somewhere else
        assert_eq!(
            run(&app, "package.path = './vendor/?.luau;' .. package.path return require('v')").unwrap(),
            "v"
        );
    }

    #[test]
    fn an_app_cannot_reach_the_host_through_a_path_or_a_native_library_it_carries() {
        let app = bundle(
            r#"{"files":{"x.so":"not a library","m.luau":"return 1","sub/inner.luau":"return require('../../m')",
            ".luaurc":"{\"aliases\": {\"here\": \"./\", \"up\": \"../..\", \"root\": \"/\", \"etc\": \"/etc\"}}"}}"#,
        );
        // the app's aliases work within its bundle
        assert_eq!(run(&app, "return tostring(require('@here/m'))").unwrap(), "1");
        // A path is resolved by Luau's require-by-string over the app's own files only (the bundle, in memory), and
        // over Lute's library compiled into the node: a path cannot climb above the bundle's root, an absolute path or
        // an alias the app carries reaches no host file, and `@std`/`@batteries` hold Lute's files and nothing else.
        for path in [
            "../etc/passwd",
            "../m",
            "./sub/inner",
            "@self/../../etc/passwd",
            "@up/etc/passwd",
            "@root/etc/passwd",
            "@etc/passwd",
            "@std/../../../etc/passwd",
            "@batteries/../etc/passwd",
        ] {
            let error = run(&app, &format!("return require({path:?})")).unwrap_err().to_string();
            assert!(error.contains("error requiring module"), "{path}: {error}");
        }
        // an absolute or climbing name with no `./`, `../` or `@` is a Lua 5.1 module name, refused as a file name
        for name in ["/etc/passwd", "..etc"] {
            let error = run(&app, &format!("return require({name:?})")).unwrap_err().to_string();
            assert!(error.contains("not found"), "{name}: {error}");
        }
        // no native module loads in an app VM: there is no native loader at all, whatever the app does to `package.cpath`
        let error = run(&app, "package.cpath = './?.so' return require('x')").unwrap_err().to_string();
        assert!(error.contains("module 'x' not found") && !error.contains("x.so"), "{error}");
    }

    /// A Luau file that is there on the host, beside the node, is not one the app can load: not by an absolute alias the
    /// app carries, by an alias to the root, by `..` past the bundle's root, by an absolute name or by an absolute
    /// `package.path`. The app's `require` reads its bundle, in memory, and nothing else (zero trust).
    #[test]
    fn an_app_reaches_no_host_file_that_is_there() {
        let host = HostFile::new("resolver");
        let app: Bundle = serde_json::from_value(serde_json::json!({
            "files": { "main.luau": "return 'main'", ".luaurc": host.config() }
        }))
        .unwrap();
        let attempts = [
            ("return require('@outside/outside')".to_owned(), "could not jump to alias"),
            (format!("return require('@root/{}/outside')", host.below_root()), "could not jump to alias"),
            ("return require('../outside')".to_owned(), "could not get parent"),
            (format!("return require('{}/outside')", host.folder), "not found"),
            (format!("package.path = '{}/?.luau' return require('outside')", host.folder), "not found"),
        ];
        for (script, refusal) in attempts {
            let answer = run(&app, &script);
            assert!(answer.as_ref().is_err_and(|e| e.to_string().contains(refusal)), "{script}: {answer:?}");
        }
    }

    /// A Luau file on the host, outside the bundle, in a folder of its own that the test removes.
    struct HostFile {
        dir: std::path::PathBuf,
        /// The folder, written with `/`.
        folder: String,
    }

    impl HostFile {
        fn new(test: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("neocloud-outside-{test}-{}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("outside.luau"), "return 'the host'").unwrap();
            assert!(dir.join("outside.luau").is_file());
            let folder = dir.to_string_lossy().replace('\\', "/");
            Self { dir, folder }
        }

        /// The folder's file-system root as this system reads it (`/`, a drive's `C:/`, a network share's
        /// `//server/share`) and the rest of its path below it, with no separator first.
        fn root(&self) -> (&str, &str) {
            let root = neoc_vm::resolve::PathStyle::NATIVE.root(&self.folder).unwrap();
            (root, self.folder[root.len()..].trim_start_matches('/'))
        }

        fn below_root(&self) -> &str {
            self.root().1
        }

        /// A `.luaurc` with the aliases `outside` (the folder) and `root` (its file-system root).
        fn config(&self) -> String {
            format!(r#"{{"aliases": {{"outside": "{}", "root": "{}"}}}}"#, self.folder, self.root().0)
        }
    }

    impl Drop for HostFile {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    /// The ports a load reaches none of: every call fails.
    struct NoPorts;

    fn unused<'a, T: 'a>() -> neocloud_ports::BoxFuture<'a, neocloud_ports::PortResult<T>> {
        Box::pin(async { anyhow::bail!("no port in this test") })
    }

    impl KvPort for NoPorts {
        fn get<'a>(
            &'a self,
            _: &'a str,
            _: &'a str,
        ) -> neocloud_ports::BoxFuture<'a, neocloud_ports::PortResult<Option<Value>>> {
            unused()
        }
        fn put<'a>(
            &'a self,
            _: &'a str,
            _: &'a str,
            _: Value,
            _: Option<f64>,
        ) -> neocloud_ports::BoxFuture<'a, neocloud_ports::PortResult<()>> {
            unused()
        }
        fn delete<'a>(
            &'a self,
            _: &'a str,
            _: &'a str,
        ) -> neocloud_ports::BoxFuture<'a, neocloud_ports::PortResult<bool>> {
            unused()
        }
        fn list<'a>(
            &'a self,
            _: &'a str,
            _: &'a str,
            _: i64,
        ) -> neocloud_ports::BoxFuture<'a, neocloud_ports::PortResult<Vec<neocloud_ports::KvEntry>>> {
            unused()
        }
        fn sweep(&self) -> neocloud_ports::BoxFuture<'_, neocloud_ports::PortResult<u64>> {
            unused()
        }
    }

    impl QueuePort for NoPorts {
        fn name(&self) -> &'static str {
            "none"
        }
        fn send<'a>(
            &'a self,
            _: &'a str,
            _: &'a str,
            _: Value,
            _: f64,
        ) -> neocloud_ports::BoxFuture<'a, neocloud_ports::PortResult<i64>> {
            unused()
        }
        fn claim(
            &self,
            _: i64,
            _: f64,
        ) -> neocloud_ports::BoxFuture<'_, neocloud_ports::PortResult<Vec<Message>>> {
            unused()
        }
        fn ack(&self, _: i64) -> neocloud_ports::BoxFuture<'_, neocloud_ports::PortResult<()>> {
            unused()
        }
        fn retry(&self, _: i64, _: f64) -> neocloud_ports::BoxFuture<'_, neocloud_ports::PortResult<()>> {
            unused()
        }
        fn dead_letter<'a>(
            &'a self,
            _: &'a Message,
            _: &'a str,
        ) -> neocloud_ports::BoxFuture<'a, neocloud_ports::PortResult<()>> {
            unused()
        }
        fn dead_letters<'a>(
            &'a self,
            _: &'a str,
        ) -> neocloud_ports::BoxFuture<'a, neocloud_ports::PortResult<Vec<neocloud_ports::DeadLetter>>>
        {
            unused()
        }
        fn redrive<'a>(
            &'a self,
            _: &'a str,
        ) -> neocloud_ports::BoxFuture<'a, neocloud_ports::PortResult<u64>> {
            unused()
        }
        fn depth<'a>(
            &'a self,
            _: &'a str,
        ) -> neocloud_ports::BoxFuture<'a, neocloud_ports::PortResult<Vec<(String, i64)>>> {
            unused()
        }
    }

    impl CachePort for NoPorts {
        fn name(&self) -> &'static str {
            "none"
        }
        fn exec<'a>(
            &'a self,
            _: &'a str,
            _: neocloud_ports::Command,
        ) -> neocloud_ports::BoxFuture<'a, neocloud_ports::PortResult<neocloud_ports::Reply>> {
            unused()
        }
    }

    impl SqlPort for NoPorts {
        fn query<'a>(
            &'a self,
            _: &'a str,
            _: &'a str,
            _: Vec<Value>,
        ) -> neocloud_ports::BoxFuture<'a, neocloud_ports::PortResult<Value>> {
            unused()
        }
        fn query_read_only<'a>(
            &'a self,
            _: &'a str,
            _: &'a str,
            _: Vec<Value>,
        ) -> neocloud_ports::BoxFuture<'a, neocloud_ports::PortResult<Value>> {
            unused()
        }
        fn exec<'a>(
            &'a self,
            _: &'a str,
            _: &'a str,
            _: Vec<Value>,
        ) -> neocloud_ports::BoxFuture<'a, neocloud_ports::PortResult<Value>> {
            unused()
        }
        fn batch<'a>(
            &'a self,
            _: &'a str,
            _: Vec<(String, Vec<Value>, bool)>,
        ) -> neocloud_ports::BoxFuture<'a, neocloud_ports::PortResult<Value>> {
            unused()
        }
    }

    impl AdapterValidator for NoPorts {
        fn validate<'a>(
            &'a self,
            _: &'a str,
            _: &'a str,
            _: Value,
            _: Vec<String>,
        ) -> neocloud_ports::BoxFuture<'a, Result<(), String>> {
            Box::pin(async { Err("no adapters in this test".to_owned()) })
        }
    }

    impl resources::ResourceHost for NoPorts {
        fn resolve<'a>(
            &'a self,
            _: &'a str,
            _: &'a neocloud_domain::resource::Uri,
        ) -> resources::ResourceResult<'a, neocloud_domain::resource::Resolved> {
            Box::pin(async { anyhow::bail!("no resources in this test") })
        }
        fn invoke<'a>(
            self: Arc<Self>,
            _: &'a str,
            _: &'a neocloud_domain::resource::Uri,
            _: Vec<Value>,
        ) -> resources::ResourceResult<'a, Vec<Value>> {
            Box::pin(async { anyhow::bail!("no resources in this test") })
        }
    }

    /// The app `bundle` loaded as a node loads a deployed revision (`Vm::load`), granted nothing: what its entry printed,
    /// line by line, or why the load failed.
    async fn deploy(bundle: Bundle) -> Result<Vec<String>, String> {
        let (tx, mut rx) = tokio::sync::mpsc::channel(64);
        let ports = Arc::new(NoPorts);
        let platform = Arc::new(Platform {
            node: "test".to_owned(),
            kv: ports.clone(),
            queue: ports.clone(),
            cache: ports.clone(),
            sql: ports.clone(),
            logs: Logs::new(tx),
            call_budget: Duration::from_secs(5),
            vm_memory_bytes: 64 << 20,
            adapters: Value::Null,
            adapter_validator: ports.clone(),
            native: Arc::new(NativeModules),
        });
        let resources = Resources { bundle: Arc::new(bundle), host: ports, carried: None };
        let loaded = Vm::load(
            "notes",
            "1",
            resources,
            &BTreeMap::new(),
            neocloud_domain::bindings::Table::new(),
            &BTreeSet::new(),
            platform,
        )
        .await;
        let mut printed = Vec::new();
        while let Ok(record) = rx.try_recv() {
            printed.push(record.message);
        }
        loaded.map(|_| printed).map_err(|error| error.to_string())
    }

    /// A deployed app, loaded as a node loads it (`Vm::load`), reads its heap's size with `collectgarbage("count")` but
    /// cannot run a full collection, which its time budget cannot interrupt (story 033 of `NeoCloud`, criterion 8; neoc's
    /// decision 038).
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_deployed_app_counts_its_heap_but_cannot_collect() {
        let main = r#"
local count = collectgarbage("count")
print(`count: {typeof(count)} {count > 0 and count == math.floor(count)}`)
print(`collectgarbage(): {select(2, pcall(collectgarbage))}`)
print(`collectgarbage("collect"): {select(2, pcall(collectgarbage, "collect"))}`)
"#;
        let app: Bundle =
            serde_json::from_value(serde_json::json!({ "files": { "main.luau": main } })).unwrap();
        assert_eq!(
            deploy(app).await.unwrap(),
            [
                "count: number true",
                "collectgarbage(): collectgarbage must be called with 'count'",
                "collectgarbage(\"collect\"): collectgarbage must be called with 'count'",
            ]
        );
    }

    /// A deployed app, loaded through `Vm::load` with its yielding `require`, loads its own bundled module and none of a
    /// host file that is there outside its bundle: not by an absolute alias it carries, an alias to the file's root, `..`
    /// past the bundle's root, an absolute name or an absolute `package.path`.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_deployed_app_loads_its_own_module_and_no_host_file_that_is_there() {
        let host = HostFile::new("deployed");
        let main = format!(
            r#"
-- the bundle's own templates, whatever `LUA_PATH` the node runs with
package.path = "./?.luau;./?/init.luau"
print("bundled: " .. require("lib.helper"))
for _, attempt in {{
    function() return require("@outside/outside") end,
    function() return require("@root/{below}/outside") end,
    function() return require("../outside") end,
    function() return require("{folder}/outside") end,
    function() package.path = "{folder}/?.luau" return require("outside") end,
}} do
    local ok, result = pcall(attempt)
    print(if ok then "reached " .. tostring(result) else (string.split(tostring(result), "\n")[1]))
end
"#,
            below = host.below_root(),
            folder = host.folder,
        );
        let app: Bundle = serde_json::from_value(serde_json::json!({
            "files": { "main.luau": main, "lib/helper.luau": "return 'the bundle'", ".luaurc": host.config() }
        }))
        .unwrap();
        let printed = deploy(app).await.unwrap();
        assert_eq!(printed.len(), 6, "{printed:#?}");
        assert_eq!(printed[0], "bundled: the bundle");
        // a path (`./`, `../`, `@`) is refused before it is resolved: the yielding `require` cannot run Luau's navigator
        // (story 030, "Path requires do not work in NeoCloud apps yet"); `an_app_reaches_no_host_file_that_is_there`
        // checks the resolver itself
        for line in &printed[1..4] {
            assert!(line.ends_with("require is not supported in this context"), "{printed:#?}");
        }
        // a name is looked for in the bundle alone, whatever `package.path` says
        assert!(printed[4].contains(&format!("module '{}/outside' not found", host.folder)), "{printed:#?}");
        assert!(printed[5].contains("module 'outside' not found"), "{printed:#?}");
        assert!(!printed.iter().any(|line| line.contains("the host")), "{printed:#?}");
    }
}
