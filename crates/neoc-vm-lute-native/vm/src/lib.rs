//! `@lute/vm`, as Lute's `lute/vm/src/{vm,spawn}.cpp` builds it: `create(path)` starts a child VM, requires the
//! module at `path` in it and returns a table with one function for each function the module exported under a string
//! key.
//!
//! - The child is a separate engine, built as a `@neoc/thread` worker is (the same grants as the parent, never more; its
//!   built-ins read-only exactly when the parent's are) and run on the same tokio runtime. It has no state in common
//!   with the parent: its globals, its `require` cache and its modules are its own.
//! - `path` is resolved as the requiring script's own `require` would resolve it, from the script that called
//!   `create`. A module that cannot be required fails the call: `Failed to spawn, target module error: <error>`, then
//!   `stacktrace:` and an empty line (Lute prints the child's stack after its `pcall` unwound it); one that returns
//!   anything but a table: `Module <path> did not return a table`. Called by native code rather than Luau
//!   (`pcall(vm.create, path)`), there is no script to require from, and the call fails as Lute's does: `require is
//!   not supported in this context`.
//! - Each returned function calls the module's function as it was when `create` returned, as Lute's do: replacing
//!   or removing an entry of the module's table afterwards does not change what is called.
//! - Calling one of the returned functions copies the arguments into the child (`nil`, booleans, numbers, strings and
//!   tables of those; anything else, a function, a userdata, a thread, is refused: `Failed to copy arguments between
//!   VMs`, after the calling line), runs the function on a new thread of the child's scheduler, and resumes the caller
//!   with a copy of what was left on that thread, as Lute's does: the arguments as they were copied in, then what
//!   it returned (`add(2, 3)` gives `2, 3, 5`). The caller waits for the answer; other threads run meanwhile. Tables are copied
//!   by value and without their metatables.
//! - A child lives as long as the table does: when the table and its functions are gone the child's loop ends.
//!
//! Known difference: a function of the child that raises makes the call raise that message (a string; any other error
//! value: `async function errored`), where Lute reports the error in the child and leaves the caller waiting for ever.

#![allow(clippy::needless_pass_by_value)] // mlua hands a function its arguments by value

use std::collections::HashMap;
use std::future::Future;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use neoc_vm_core::engine::{WorkerEngineFn, worker_engine};
use neoc_vm_core::lifecycle::{Life, Role, async_function as host_async_function};
use neoc_vm_core::log_sink::{LogFn, log_sink, set_log_sink};
use neoc_vm_core::lute::{LuteError, LuteResult, async_function, type_error};
use neoc_vm_core::mlua::{self, Lua, MultiValue, Table, Value};
use neoc_vm_core::scheduler::{Scheduler, defer_thread};
use tokio::sync::{Mutex as AsyncMutex, mpsc, oneshot};

neoc_vm_core::inventory::submit! {
    neoc_vm_core::lute::LuteModule { name: "vm", open }
}

/// How deep a table may nest before a copy is refused (Lute's recursive copy would overflow its stack first).
const MAX_DEPTH: usize = 200;

/// How far up the stack the code that called `create` is, seen from the body that starts the work: the body (0),
/// mlua's wrapper that polls the future (1), the raising wrapper (2), the caller (3).
const CALLER: usize = 3;

/// A value as Lute copies it between VMs (`copyLuauObject`).
#[derive(Clone)]
enum Data {
    Nil,
    Boolean(bool),
    Number(f64),
    String(Vec<u8>),
    Table(Vec<(Data, Data)>),
}

/// `copyLuauObject` out of a VM: `None` for a type Lute cannot copy.
fn pack(value: &Value, depth: usize) -> Option<Data> {
    match value {
        Value::Nil => Some(Data::Nil),
        Value::Boolean(flag) => Some(Data::Boolean(*flag)),
        #[allow(clippy::cast_precision_loss)] // Luau numbers are doubles
        Value::Integer(number) => Some(Data::Number(*number as f64)),
        Value::Number(number) => Some(Data::Number(*number)),
        Value::String(text) => Some(Data::String(text.as_bytes().to_vec())),
        Value::Table(table) if depth < MAX_DEPTH => {
            let mut pairs = Vec::new();
            for pair in table.pairs::<Value, Value>() {
                let (key, value) = pair.ok()?;
                pairs.push((pack(&key, depth + 1)?, pack(&value, depth + 1)?));
            }
            Some(Data::Table(pairs))
        }
        _ => None,
    }
}

/// `copyLuauObject` into a VM.
fn unpack(lua: &Lua, data: &Data) -> mlua::Result<Value> {
    Ok(match data {
        Data::Nil => Value::Nil,
        Data::Boolean(flag) => Value::Boolean(*flag),
        Data::Number(number) => Value::Number(*number),
        Data::String(bytes) => Value::String(lua.create_string(bytes)?),
        Data::Table(pairs) => {
            let table = lua.create_table()?;
            for (key, value) in pairs {
                table.raw_set(unpack(lua, key)?, unpack(lua, value)?)?;
            }
            Value::Table(table)
        }
    })
}

fn pack_all<'a>(values: impl IntoIterator<Item = &'a Value>) -> Option<Vec<Data>> {
    values.into_iter().map(|value| pack(value, 0)).collect()
}

fn unpack_all(lua: &Lua, values: &[Data]) -> mlua::Result<MultiValue> {
    values.iter().map(|data| unpack(lua, data)).collect()
}

/// The answer to a call: what the function returned, or the message it failed with.
type Answer = Result<Vec<Data>, String>;

/// One call crossing into a child.
struct Call {
    name: String,
    args: Vec<Data>,
    reply: oneshot::Sender<Answer>,
}

/// What the parent learns of the child's start: the names of the functions it exported, or why it did not start.
type Ready = Result<Vec<String>, String>;

/// The module's table.
///
/// # Errors
/// Fails when the engine cannot allocate the table or a function.
pub fn open(lua: &Lua) -> mlua::Result<Table> {
    let vm = lua.create_table()?;
    vm.raw_set("create", async_function(lua, create)?)?;
    vm.set_readonly(true);
    Ok(vm)
}

/// `<short_src>:<line>: ` of the Luau code `level` up the stack, as `luaL_where` gives it.
fn position(lua: &Lua, level: usize) -> String {
    lua.inspect_stack(level, |debug| {
        let line = debug.current_line().filter(|line| *line > 0)?;
        let source = debug.source();
        Some(format!("{}:{line}: ", source.short_src.as_deref().unwrap_or("?")))
    })
    .flatten()
    .unwrap_or_default()
}

/// `luaL_checkstring` on the first argument: a string, or a number's string form.
fn path_argument(lua: &Lua, args: &MultiValue) -> LuteResult<String> {
    match args.front() {
        Some(Value::String(text)) => Ok(text.to_string_lossy()),
        Some(number @ (Value::Integer(_) | Value::Number(_))) => {
            Ok(lua.coerce_string(number.clone())?.map_or_else(String::new, |text| text.to_string_lossy()))
        }
        other => Err(type_error(other, 1, "create", "string")),
    }
}

/// What `create` fails with when the code that called it is not Luau code (`pcall(vm.create, path)`): Lute requires
/// the module as the calling chunk would, and a native caller has no chunk to require from.
const NO_REQUIRER: &str =
    "Failed to spawn, target module error: require is not supported in this context\nstacktrace:\n";

/// What `create` fails with on an engine that has no way to build another (neoc's own).
const CANNOT_BUILD: &str = "Failed to spawn, this engine cannot build a VM for the module";

/// What `create` fails with when there is no tokio runtime to run the child on (neoc's own).
const NO_RUNTIME: &str = "Failed to spawn, there is no runtime to run the VM on";

/// `vm.create(path)`: start the child, wait for it to load the module, and return the table of functions that call
/// into it.
fn create(lua: &Lua, args: MultiValue) -> LuteResult<impl Future<Output = LuteResult<Table>> + use<>> {
    let path = path_argument(lua, &args)?;
    let native_caller = lua.inspect_stack(CALLER, |debug| debug.source().what == "C").unwrap_or(true);
    if native_caller {
        return Err(LuteError::Located(NO_REQUIRER.to_owned()));
    }
    let build = worker_engine(lua)
        // coverage-unit-only: every engine neoc runs a script on has a worker factory, so the built binary never meets one without. Unit test: `tests::an_engine_that_cannot_build_a_vm_says_so`
        .ok_or_else(|| LuteError::Located(CANNOT_BUILD.to_owned()))?;
    tokio::runtime::Handle::try_current()
        // coverage-unit-only: neoc drives every script from inside its tokio runtime, so the built binary never calls `create` outside one. Unit test: `tests::a_vm_needs_a_runtime_to_run_on`
        .map_err(|_| LuteError::Located(NO_RUNTIME.to_owned()))?;
    // the script that called `create`: where the module's path is resolved from
    let caller = lua
        .inspect_stack(CALLER, |debug| debug.source().source.map(std::borrow::Cow::into_owned))
        .flatten()
        .unwrap_or_default();
    let here = position(lua, CALLER);
    let life = Life::of(lua);

    let (calls, from_parent) = mpsc::unbounded_channel();
    let (ready, started) = oneshot::channel();
    life.spawn(run_child(Child {
        build,
        life: life.clone(),
        caller,
        path,
        sink: log_sink(lua),
        ready,
        from_parent,
    }));
    let calls = Arc::new(calls);
    let stopped = Arc::new(AtomicBool::new(false));
    let lua = lua.clone();
    Ok(async move {
        let names = match started.await {
            Ok(Ok(names)) => names,
            Ok(Err(message)) => return Err(LuteError::Plain(here + &message)),
            Err(_) => {
                // coverage-excluded: the child's task is dropped before it loads only when the engine's registry shuts down, and the run that waits here ends in the same turn (its scheduler returns on the shutdown), before any script can read this answer.
                return Err(LuteError::Plain(here + "Failed to spawn, the VM stopped before it loaded"));
            }
        };
        let exports = lua.create_table()?;
        for name in names {
            exports.raw_set(name.as_str(), forwarder(&lua, name.clone(), calls.clone(), stopped.clone())?)?;
        }
        Ok(exports)
    })
}

/// A function of the parent that calls `name` in the child: `crossVmMarshall`.
fn forwarder(
    lua: &Lua,
    name: String,
    calls: Arc<mpsc::UnboundedSender<Call>>,
    stopped: Arc<AtomicBool>,
) -> mlua::Result<mlua::Function> {
    async_function(lua, move |lua, args: MultiValue| -> LuteResult<_> {
        let copied = pack_all(&args)
            .ok_or_else(|| LuteError::Located("Failed to copy arguments between VMs".to_owned()))?;
        let (reply, answer) = oneshot::channel();
        // a call that found the child stopped (its answer was dropped) marked it before it returned, so the next call
        // refuses here, whether or not the child's receiver has been dropped yet
        let sent = !stopped.load(Ordering::SeqCst)
            && calls.send(Call { name: name.clone(), args: copied, reply }).is_ok();
        let lua = lua.clone();
        let stopped = stopped.clone();
        Ok(async move {
            if !sent {
                // coverage-unit-only: the child's loop ends only when its engine fails or the registry shuts down, neither of which a script can bring about while it still calls the child. Unit test: `tests::a_child_that_fails_after_it_started_answers_no_more`
                return Err(LuteError::Plain("the VM is no longer running".to_owned()));
            }
            match answer.await {
                Ok(Ok(values)) => {
                    // Lute answers with what is left on the caller's stack: the caller's own arguments (the same
                    // values: a table keeps its identity and metatable), then the child's results
                    let mut answer = args;
                    answer.extend(unpack_all(&lua, &values)?);
                    Ok(answer)
                }
                Ok(Err(message)) => Err(LuteError::Plain(message)),
                // coverage-unit-only: a call is dropped unanswered only when the child's engine fails (it refuses memory) or the registry shuts down, neither of which a script can bring about. Unit test: `tests::a_child_that_fails_after_it_started_answers_no_more`
                Err(_) => {
                    // coverage-unit-only: a call is dropped unanswered only when the child's engine fails (it refuses memory) or the registry shuts down, neither of which a script can bring about. Unit test: `tests::a_child_that_fails_after_it_started_answers_no_more`
                    stopped.store(true, Ordering::SeqCst);
                    // coverage-unit-only: a call is dropped unanswered only when the child's engine fails (it refuses memory) or the registry shuts down, neither of which a script can bring about. Unit test: `tests::a_child_that_fails_after_it_started_answers_no_more`
                    Err(LuteError::Plain("the VM stopped before it answered".to_owned()))
                }
            }
        })
    })
}

/// What the child's task is started with.
struct Child {
    build: WorkerEngineFn,
    life: Life,
    caller: String,
    path: String,
    sink: Option<LogFn>,
    ready: oneshot::Sender<Ready>,
    from_parent: mpsc::UnboundedReceiver<Call>,
}

/// The pending calls of a child, by the number it hands its script for each.
type Pending = Arc<Mutex<HashMap<u64, oneshot::Sender<Answer>>>>;

/// The parent's wait for the child's start, answered once.
type Handshake = Arc<Mutex<Option<oneshot::Sender<Ready>>>>;

/// The child's main thread: load the module, tell the parent what it exports, then start a thread for each call.
/// `load` returns the module's table (or nothing, when it failed and the parent has been told), `next_call` waits
/// for a call (its number, the function's name, the arguments), `start` queues a thread, `finish` answers a call.
const MAIN: &str = r"
local load, next_call, start, finish = ...
local exports
local function run(id, name, ...)
    finish(id, pcall(exports[name], ...))
end
return function()
    exports = load()
    if exports == nil then
        return
    end
    while true do
        local call = table.pack(next_call())
        if call[1] == nil then
            return
        end
        start(run, table.unpack(call, 1, call.n))
    end
end
";

/// The Luau that requires the module as a script of the caller's would, and settles what a failure reads as, as Lute's
/// `require` words it.
///
/// - A path must start `./`, `../` or `@`, as Lute's resolver demands (neoc's own `require` also searches
///   `package.path` for a bare name).
/// - Backslashes are read as slashes before the check, as Lute does, and the resolver's message names the path the
///   script gave.
/// - A message follows `stacktrace:` and nothing: Lute's `lua_spawn` adds the stack of the child's main state after
///   its `lua_pcall` has unwound it, which is empty.
/// - An error value that is a table (or any non-string) reads `unknown error while running module`, as Lute's `require`
///   gives it (neoc's `require` hands the table through).
/// - An engine error (a syntax error in the module) reads as its message alone, without the prefix and the traceback
///   neoc's engine adds.
const REQUIRE: &str = r#"
local path = ...
local ok, result
local normalized = string.gsub(path, "\\", "/")
if string.sub(normalized, 1, 2) == "./" or string.sub(normalized, 1, 3) == "../" or string.sub(normalized, 1, 1) == "@" then
    ok, result = pcall(require, normalized)
else
    ok, result = false, `error requiring module "{path}": require path must start with a valid prefix: ./, ../, or @`
end
if not ok then
    -- the resolver names the path it was given, which is the normalised one: name the one the script gave
    local named = `error requiring module "{normalized}"`
    if type(result) == "string" and string.sub(result, 1, #named) == named then
        result = `error requiring module "{path}"` .. string.sub(result, #named + 1)
    end
    if type(result) == "userdata" then
        result = string.gsub(string.gsub(tostring(result), "^syntax error: ", ""), "\nstack traceback:.*$", "")
    elseif type(result) ~= "string" then
        result = "unknown error while running module"
    end
    result ..= "\nstacktrace:\n"
end
return ok, result
"#;

async fn run_child(child: Child) {
    let Child { build, life, caller, path, sink, ready, from_parent } = child;
    let ready: Handshake = Arc::new(Mutex::new(Some(ready)));
    if let Err(error) = serve(build, life, caller, path, sink, ready.clone(), from_parent).await {
        // coverage-unit-only: the child's engine fails to start only where the engine cannot be built (neoc's factory always can) and after it started only when it refuses memory, neither of which a script can bring about. Unit test: `tests::a_child_that_cannot_be_built_fails_create`
        let message = format!("Failed to spawn, target module error: {error}");
        // coverage-unit-only: as above. Unit test: `tests::a_child_that_cannot_be_built_fails_create`
        if !settle(&ready, Err(message)) {
            // coverage-unit-only: the child's engine fails after the parent has its table only when it refuses memory, which a script cannot bring about. Unit test: `tests::a_child_that_fails_after_it_started_answers_no_more`
            tracing::warn!(error = %error, "a VM made by @lute/vm failed");
            // coverage-unit-only: as above. Unit test: `tests::a_child_that_fails_after_it_started_answers_no_more`
        }
        // coverage-unit-only: as above. Unit test: `tests::a_child_that_cannot_be_built_fails_create`
    }
}

/// Tell the parent how the start went, once; whether it was still waiting.
fn settle(ready: &Handshake, outcome: Ready) -> bool {
    let sender = ready.lock().unwrap_or_else(PoisonError::into_inner).take();
    sender.is_some_and(|sender| sender.send(outcome).is_ok())
}

/// `require` the module in the child as `caller` would, and tell the parent what came back.
fn load_module(lua: &Lua, ready: &Handshake, caller: &str, path: &str) -> mlua::Result<Value> {
    let chunk = lua.load(REQUIRE).set_name(caller);
    let (loaded, value): (bool, Value) = chunk.call(path)?;
    if !loaded {
        // the Luau always words a failure as a string
        // a Luau error string need not be UTF-8: keep the diagnostic whatever its bytes
        let text = lua.coerce_string(value)?.map_or_else(String::new, |text| text.to_string_lossy());
        let message = format!("Failed to spawn, target module error: {text}");
        settle(ready, Err(message));
        return Ok(Value::Nil);
    }
    let Value::Table(exports) = value else {
        settle(ready, Err(format!("Module {path} did not return a table")));
        return Ok(Value::Nil);
    };
    // the functions as the module returned them: Lute keeps a reference to each when the VM is created, so a module
    // that later replaces or removes an entry of its table does not change what the parent's functions call
    let mut names = Vec::new();
    let functions = lua.create_table()?;
    for pair in exports.pairs::<Value, Value>() {
        if let (Value::String(name), Value::Function(function)) = pair? {
            names.push(name.to_string_lossy());
            functions.raw_set(name, function)?;
        }
    }
    settle(ready, Ok(names));
    Ok(Value::Table(functions))
}

async fn serve(
    build: WorkerEngineFn,
    life: Life,
    caller: String,
    path: String,
    sink: Option<LogFn>,
    ready: Handshake,
    from_parent: mpsc::UnboundedReceiver<Call>,
) -> mlua::Result<()> {
    let lua = build(life)?;
    if let Some(sink) = sink {
        // coverage-unit-only: `neoc run` takes no log sink (an embedder such as NeoCloud installs one), so the built binary has none to hand on. Unit test: `tests::a_child_reports_to_its_parents_log`
        set_log_sink(&lua, sink);
        // coverage-unit-only: as above. Unit test: `tests::a_child_reports_to_its_parents_log`
    }
    let pending: Pending = Arc::default();
    let next_id = Arc::new(AtomicU64::new(1));
    let from_parent = Arc::new(AsyncMutex::new(from_parent));

    let load = lua.create_function(move |lua, ()| load_module(lua, &ready, &caller, &path))?;
    let next_call = {
        let pending = pending.clone();
        host_async_function(&lua, Role::Wait, move |lua: Lua, (): ()| {
            let (pending, next_id, from_parent) = (pending.clone(), next_id.clone(), from_parent.clone());
            async move {
                let Some(call) = from_parent.lock().await.recv().await else {
                    return Ok(MultiValue::new());
                };
                let id = next_id.fetch_add(1, Ordering::Relaxed);
                pending.lock().unwrap_or_else(PoisonError::into_inner).insert(id, call.reply);
                let mut values = MultiValue::new();
                values.push_back(Value::Integer(i64::try_from(id).unwrap_or(i64::MAX)));
                values.push_back(Value::String(lua.create_string(&call.name)?));
                values.extend(unpack_all(&lua, &call.args)?);
                Ok(values)
            }
        })?
    };
    let start = lua.create_function(|lua, (body, args): (mlua::Function, MultiValue)| {
        defer_thread(lua, lua.create_thread(body)?, args)
    })?;
    let finish = lua.create_function(move |_, (id, ok, rest): (i64, bool, MultiValue)| {
        let reply = u64::try_from(id)
            .ok()
            .and_then(|id| pending.lock().unwrap_or_else(PoisonError::into_inner).remove(&id));
        let Some(reply) = reply else { return Ok(()) };
        let answer = if ok {
            pack_all(&rest).ok_or_else(|| "Failed to copy arguments between VMs".to_owned())
        } else {
            Err(match rest.front() {
                Some(Value::String(text)) => text.to_string_lossy(),
                _ => "async function errored".to_owned(),
            })
        };
        let _ = reply.send(answer);
        Ok(())
    })?;
    let main: mlua::Function = lua.load(MAIN).set_name("=lute").call((load, next_call, start, finish))?;
    Scheduler::run(&lua, main).await
}

#[cfg(test)]
#[path = "lib_tests.rs"]
mod tests;
