//! The engine factory: a Luau state with the curated standard library, the runtime's state and a `require`
//! over the modules.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};

use mlua::chunk::{AsChunk, Chunk, ChunkMode};
use mlua::{Lua, StdLib, Value};

use crate::lifecycle::Life;
use crate::package::PackageConfig;
use crate::scheduler::Scheduler;

/// Globals removed after the standard libraries load, so the engine offers what Lute's runtime offers a script and
/// nothing more (Lute opens every Luau library, then removes `getfenv` and `setfenv`: `luaL_openlibs` and
/// `setupState` in Lute's `runtime.cpp`). Each removed global is one Lute does not have: runtime code loading
/// (`loadstring`, which mlua adds to Luau, and Lua 5.1's `load`, `dofile`, `loadfile`), environment tampering
/// (`getfenv`, `setfenv`), mlua's GC control (`collectgarbage`, which mlua adds with Lua 5.1's options; Luau's VM has
/// none, and neoc installs its own, [`install_collect_garbage`]), mlua's file-system `require` (the engine's own is
/// installed by [`package::install`](crate::package::install)) and `string.dump`.
/// The `io` and `package` libraries are not opened either and stay on the list so a library a future mlua opens by
/// default is removed. Paths are dotted; the last segment is the key removed from its parent table.
///
/// `coroutine.close` stays, as in Lute: an engine with a scheduler makes it tell the scheduler
/// ([`install_runtime_state`]), so a `@neoc/task` task whose thread is closed ends as cancelled.
const STRIPPED_GLOBALS: &[&str] = &[
    "load",
    "loadstring",
    "dofile",
    "loadfile",
    "getfenv",
    "setfenv",
    "module",
    "collectgarbage",
    "require",
    "string.dump",
    "io",
    "package",
];

/// A fresh engine: Luau's libraries as Lute offers them (`coroutine`, `table`, `string`, `utf8`, `math`, `bit32`,
/// `buffer`, `os`, `debug`, `vector`, `integer`, and the base library mlua always opens), the globals Lute does not have
/// stripped, `package` and `require` over every module (`require("<namespace>:<name>")`), then the built-ins made
/// read-only as Lute makes them ([`make_read_only`]).
///
/// # Errors
/// Fails when the engine or a module cannot be set up.
pub fn make_engine() -> mlua::Result<Lua> {
    make_engine_in(Life::new())
}

/// [`make_engine`] whose spawned work (tasks, workers) registers with `life`: an embedder that unloads the script
/// calls [`Life::shutdown`], and a `@neoc/thread` worker joins the registry of the engine that started it.
///
/// # Errors
/// Fails when the engine or a module cannot be set up.
pub fn make_engine_in(life: Life) -> mlua::Result<Lua> {
    crate::package::make_engine(life, &PackageConfig::default())
}

/// How an embedder builds the engine of a `@neoc/thread` worker its script starts: given the script's [`Life`] (the
/// worker's tasks and workers join it), the engine, offered what the embedder offers its scripts.
pub type WorkerEngineFn = Arc<dyn Fn(Life) -> mlua::Result<Lua> + Send + Sync>;

struct WorkerEngine(WorkerEngineFn);

/// Install the [`WorkerEngineFn`] of this engine's scripts. [`package::install`](crate::package::install) installs one that
/// builds an engine like it. A bare engine ([`make_bare_engine`])
/// has none, and `@neoc/thread` refuses to start a worker on it until this is called: a worker is never offered more
/// than its parent without the embedder saying so. An embedder that replaces the `require` of a [`make_engine_in`]
/// engine with a narrower one must call this too.
pub fn set_worker_engine(lua: &Lua, factory: WorkerEngineFn) {
    lua.set_app_data(WorkerEngine(factory));
}

/// How `@neoc/thread` builds a worker's engine for the script that runs in `lua`, or `None` when the engine has no
/// [`WorkerEngineFn`] (a bare engine whose embedder did not say how).
#[must_use]
pub fn worker_engine(lua: &Lua) -> Option<WorkerEngineFn> {
    lua.app_data_ref::<WorkerEngine>().map(|factory| factory.0.clone())
}

/// What the modules keep per engine: the registry of what the script spawns and the `@neoc/task` scheduler over it.
/// [`make_engine_in`] sets it; an embedder that builds its own engine from [`make_bare_engine`] and offers the modules
/// itself calls this first.
///
/// `coroutine.close` is made to tell the scheduler when a script closes one of its threads
/// ([`install_close`](crate::scheduler::install_close)); an engine that cannot allocate that wrapper keeps Luau's own,
/// and a closed task then ends when its wait does. The scheduler's loop function is made here too, so starting a loop
/// later cannot fail. This is the one way to give an engine a scheduler.
///
/// What can fail is done before anything is published: an install that fails leaves the engine as it was (no
/// scheduler on a fresh one; the scheduler and registry it had, still working, on one that had them).
///
/// # Errors
/// The engine cannot allocate the scheduler's loop function (a memory limit).
pub fn install_runtime_state(lua: &Lua, life: Life) -> mlua::Result<()> {
    let scheduler = Scheduler::with_life(life.clone());
    crate::scheduler::install_step(lua, &scheduler)?;
    Life::adopt(lua, life);
    lua.set_app_data(scheduler);
    // only out of memory fails here, and the engine still works without the wrapper
    let _wrapped = crate::scheduler::install_close(lua);
    Ok(())
}

/// An engine with the curated standard library and nothing else: no modules, no scheduler and no `require`. For an
/// embedder that offers some of the modules itself ([`modules::build`](crate::modules::build), after [`install_runtime_state`]). A
/// script on it cannot start a `@neoc/thread` worker until the embedder says how to build one ([`set_worker_engine`],
/// which [`package::install`](crate::package::install) calls). Its built-ins are still writable: an embedder that
/// wants them read-only as Lute has them calls [`make_read_only`] once it has set the engine up.
///
/// # Errors
/// Fails when the engine or a library cannot be set up.
pub fn make_bare_engine() -> mlua::Result<Lua> {
    crate::host::install();
    let lua = Lua::new_with(
        StdLib::COROUTINE
            | StdLib::TABLE
            | StdLib::STRING
            | StdLib::UTF8
            | StdLib::MATH
            | StdLib::BIT
            | StdLib::BUFFER
            | StdLib::OS
            | StdLib::DEBUG
            | StdLib::VECTOR
            | StdLib::INTEGER,
        mlua::LuaOptions::new(),
    )?;
    crate::tune::tune(&lua)?;
    // `package` is writable (`package.path`), so what a chunk reads of it is never settled when the chunk loads
    lua.set_compiler(compiler().set_mutable_globals(["package"]));
    publish_array_metatable(&lua)?;
    crate::suspending::publish(&lua)?;
    strip_unsafe_globals(&lua)?;
    install_collect_garbage(&lua)?;
    lock_string_metatable(&lua)?;
    install_assert(&lua)?;
    keep_built_ins(&lua)?;
    Ok(lua)
}

/// Lute's compiler settings (`lute/require/src/options.cpp`): a local function called once may be inlined, so a stack
/// trace lists the frames Lute's does. Type information, which Lute's have not, is what native code knows a parameter's
/// type from: `data: buffer` halves the time of a loop over it. Debug level 2 (the names of local variables) costs
/// nothing while a script runs.
fn compiler() -> mlua::chunk::Compiler {
    mlua::chunk::Compiler::new().set_optimization_level(2).set_debug_level(2).set_type_info_level(1)
}

/// A chunk of neoc's own Luau, compiled once for all engines of the process: compiling them again was a third of what an
/// engine cost to make. Only what neoc compiled itself is loaded as bytecode: a script's never is ([`load_source`]).
///
/// # Errors
/// Fails when `source` does not compile, which is a bug in neoc.
#[track_caller]
pub(crate) fn own_chunk(lua: &Lua, source: &'static str) -> mlua::Result<Chunk<'static>> {
    static COMPILED: Mutex<BTreeMap<&'static str, Arc<[u8]>>> = Mutex::new(BTreeMap::new());
    let mut compiled = COMPILED.lock().unwrap_or_else(PoisonError::into_inner);
    let bytecode = if let Some(bytecode) = compiled.get(source) {
        bytecode.clone()
    } else {
        let bytecode: Arc<[u8]> = compiler().compile(source)?.into();
        compiled.insert(source, bytecode.clone());
        bytecode
    };
    drop(compiled);
    Ok(lua.load(bytecode.to_vec()).set_mode(ChunkMode::Binary))
}

/// The built-ins as [`make_bare_engine`] made them, before any script ran: a read-only copy of the global table, each
/// library copied too ([`built_ins`]).
struct Originals(mlua::Table);

/// Keeps a copy of the built-ins as they are now, for the code the host builds later ([`built_ins`]): a script that
/// shadows or overwrites a global (`coroutine = {}`) changes nothing in the copy.
fn keep_built_ins(lua: &Lua) -> mlua::Result<()> {
    let copy = lua.create_table()?;
    for pair in lua.globals().pairs::<Value, Value>() {
        let (name, value) = pair?;
        if name.to_string().ok().as_deref() == Some("_G") {
            continue;
        }
        let value = match value {
            Value::Table(library) => {
                let own = lua.create_table()?;
                for entry in library.pairs::<Value, Value>() {
                    let (key, value) = entry?;
                    own.raw_set(key, value)?;
                }
                own.set_readonly(true);
                Value::Table(own)
            }
            other => other,
        };
        copy.raw_set(name, value)?;
    }
    copy.set_readonly(true);
    lua.set_app_data(Originals(copy));
    Ok(())
}

/// The built-ins as the engine was made, for code the host builds while a script runs (mlua's wrapper of an async
/// function, which reads `coroutine.yield` from the globals as it is made; the Luau that raises a Lute module's errors):
/// whatever the script did to its globals (`coroutine = {}`, `error = nil`, in an engine whose built-ins stay writable
/// too), that code gets Luau's own. Read-only. An engine [`make_bare_engine`] did not make has no such copy: its
/// globals as they are now.
///
/// # Errors
/// Never in an engine [`make_bare_engine`] made; kept fallible for the engines it did not.
pub fn built_ins(lua: &Lua) -> mlua::Result<mlua::Table> {
    Ok(lua.app_data_ref::<Originals>().map_or_else(|| lua.globals(), |originals| originals.0.clone()))
}

/// Runs `make` with the running thread's globals set to the engine's own built-ins ([`built_ins`]), and puts the
/// script's back afterwards: for what reads the globals as it is made (`Lua::create_async_function`). An engine
/// [`make_bare_engine`] did not make runs `make` on its globals as they are.
///
/// # Errors
/// What `make` fails with, or the globals cannot be swapped.
pub fn on_built_ins<T>(lua: &Lua, make: impl FnOnce() -> mlua::Result<T>) -> mlua::Result<T> {
    let Some(originals) = lua.app_data_ref::<Originals>().map(|originals| originals.0.clone()) else {
        return make();
    };
    on_globals(lua, originals, make)
}

/// Runs `make` with `globals` as the running thread's, and puts the thread's own back afterwards.
fn on_globals<T>(lua: &Lua, globals: mlua::Table, make: impl FnOnce() -> mlua::Result<T>) -> mlua::Result<T> {
    let own = lua.globals();
    lua.set_globals(globals)?;
    let result = make();
    lua.set_globals(own)?;
    result
}

/// The function of a chunk that runs on `globals`. Luau settles the built-ins a chunk names as it loads it, from the
/// globals of the *thread that loads it*, so those are `globals` for as long as that takes: else a module would get what
/// the script that requires it had put in a built-in's place.
///
/// # Errors
/// The chunk does not compile.
pub(crate) fn load_on(lua: &Lua, globals: mlua::Table, chunk: Chunk<'_>) -> mlua::Result<mlua::Function> {
    on_globals(lua, globals.clone(), || chunk.set_environment(globals).into_function())
}

/// Makes the built-ins read-only as Lute does once its state is set up (`luaL_sandbox`, then each script and each
/// module it requires run on a thread given a global table of its own over them, `luaL_sandboxthread`). Afterwards:
/// - every library table (`string`, `table`, `math`, `os`, ...) and the global table itself (`_G`) refuse a write:
///   `string.x = 1` and `_G.x = 1` raise "attempt to modify a readonly table";
/// - the main script's own global (`x = 1`, or `print = myprint`) goes to its global table and shadows the built-in
///   for it alone, as in Lute;
/// - each module `require` loads by path (`./util`, `@std/test`, see [`luau_require`](crate::luau_require)) runs on a
///   global table of its own over the built-ins ([`module_environment`]): its globals do not reach the script or other
///   modules, and the script's (a shadowed `print`) do not reach it, Lute's `@std` included. A module the Lua 5.1
///   loaders find by name (`require("util")`) shares the script's globals, as Lua 5.1's modules do;
/// - the string metatable is read-only, and `getmetatable("")` gives it, as in Lute (it no longer answers `"locked"`);
/// - `package` stays writable (Lute has no `package`; Lua's `package.path` and `package.preload` are the script's to
///   change). The tables inside a library (`package.loaded`) were never frozen;
/// - a `@neoc/thread` worker the script starts is made read-only too, whatever builds it ([`set_worker_engine`] before
///   this call): an engine that never calls this keeps writable built-ins in its workers as in itself.
///
/// Call it last, on an engine no script has run in yet: a global the host sets afterwards (`lua.globals().set`) lands
/// in the main script's global table, which modules required by path do not read. Calling it again does nothing.
///
/// As in Lute, each global table is marked safe (`lua_setsafeenv`): Luau settles a built-in such as `math.abs` when a
/// chunk loads, and calls it by its fast path. Two things keep that true:
/// - `package` is the one built-in that is not read-only, so the compiler is told that it changes: a chunk that sets
///   `package.path` reads the new value at once;
/// - Luau settles a script's own globals too (`state.count`), which holds only while one chunk is on the table. A second
///   one loaded on it (a module found by name, `luau.load` without an environment) takes the mark away first, for the
///   chunks already there as well.
///
/// # Errors
/// Fails when Luau cannot make the change (out of memory).
pub fn make_read_only(lua: &Lua) -> mlua::Result<()> {
    if lua.app_data_ref::<BuiltIns>().is_some() {
        return Ok(());
    }
    if let Some(meta) = lua.type_metatable::<mlua::LuaString>() {
        meta.raw_set("__metatable", Value::Nil)?;
        meta.set_readonly(true);
    }
    let globals = lua.globals();
    for pair in globals.pairs::<Value, Value>() {
        let (name, value) = pair?;
        if let Value::Table(library) = value
            && name.to_string().ok().as_deref() != Some("package")
        {
            library.set_readonly(true);
        }
    }
    globals.set_readonly(true);
    // what every global table of a script or module reads through to (`luaL_sandboxthread`)
    let reads = lua.create_table()?;
    reads.raw_set("__index", globals)?;
    reads.set_readonly(true);
    let own = lua.create_table()?;
    own.set_metatable(Some(reads.clone()))?;
    own.set_safeenv(true);
    lua.set_globals(own)?;
    lua.set_app_data(BuiltIns(reads));
    if let Some(factory) = worker_engine(lua) {
        set_worker_engine(
            lua,
            Arc::new(move |life| {
                let worker = factory(life)?;
                make_read_only(&worker)?;
                Ok(worker)
            }),
        );
    }
    Ok(())
}

/// The metatable of every global table [`make_read_only`] makes: `__index` is the frozen built-ins.
struct BuiltIns(mlua::Table);

/// The global table a module gets in an engine made read-only ([`make_read_only`]): a new table of its own that reads
/// through to the frozen built-ins, as Lute gives each module it requires (`luaL_sandboxthread`). `None` in an engine
/// whose built-ins stay writable, where a module runs on the engine's globals.
///
/// # Errors
/// Fails when Luau cannot allocate the table.
pub fn module_environment(lua: &Lua) -> mlua::Result<Option<mlua::Table>> {
    let Some(reads) = lua.app_data_ref::<BuiltIns>().map(|built_ins| built_ins.0.clone()) else {
        return Ok(None);
    };
    let own = lua.create_table()?;
    own.set_metatable(Some(reads))?;
    own.set_safeenv(true);
    Ok(Some(own))
}

/// The global `assert`: a falsy first argument raises the second, anything else returns every argument. A message that
/// is a string or a number (or none: `"assertion failed!"`) is raised after the caller's position, as Luau's
/// `luaL_error` raises it (`./main.luau:1: assertion msg`); any other value is raised **as it is**, where Luau's own
/// refuses it, so the typed error of `assert(fs.read(path))` reaches a `pcall` with its `kind` and fields intact.
const ASSERT: &str = r##"
local select, error, type = select, error, type
return function(...)
    if select("#", ...) == 0 then
        error("missing argument #1 to 'assert' (value expected)", 2)
    end
    local value, message = ...
    if value then
        return ...
    end
    if message == nil then
        message = "assertion failed!"
    end
    local kind = type(message)
    error(message, if kind == "string" or kind == "number" then 2 else 0)
end
"##;

fn install_assert(lua: &Lua) -> mlua::Result<()> {
    let assert: mlua::Function = own_chunk(lua, ASSERT)?.set_name("=assert").call(())?;
    lua.globals().raw_set("assert", assert)
}

/// What `collectgarbage` says to an option it does not have, in an engine that collects ([`allow_collection`]): the
/// words of Luau's command line (`CLI/src/Repl.cpp`).
const COLLECT_OR_COUNT: &str = "collectgarbage must be called with 'count' or 'collect'";

/// What `collectgarbage` says to any option but `count` in an engine that only counts.
const COUNT_ONLY: &str = "collectgarbage must be called with 'count'";

/// Marks an engine whose `collectgarbage` runs a collection ([`allow_collection`]).
struct Collects;

/// Installs `collectgarbage`, which Lute does not have (decision 038 of neoc's requirements), with the options of
/// Luau's command line, the only `collectgarbage` Luau has: `"collect"` (the default) runs a full collection and
/// returns nothing, `"count"` returns the heap's size in whole KiB (`lua_gc(L, LUA_GCCOUNT, 0)`, as `gcinfo` gives
/// it). Until [`allow_collection`] is called the engine only counts, so an embedder that builds its own engine from
/// [`make_bare_engine`] (a `NeoCloud` app) lets no script run a collection, which no time budget can interrupt.
fn install_collect_garbage(lua: &Lua) -> mlua::Result<()> {
    // Luau's own `gcinfo` is `lua_gc(L, LUA_GCCOUNT, 0)`, the count Luau's command line gives (mlua's
    // `used_memory` counts its allocator's bytes, which is more)
    let gcinfo: mlua::Function = lua.globals().raw_get("gcinfo")?;
    let collect =
        crate::lute::function(lua, move |lua, option: Value| collect_garbage(lua, &gcinfo, &option))?;
    lua.globals().raw_set("collectgarbage", collect)
}

/// The longest option, `"collect"`, and one byte more: what of a string option is compared, so that a longer one is
/// told apart without reading the rest of it.
const OPTION_PREFIX: usize = 8;

/// What `collectgarbage` does with the option it was given.
#[derive(Debug, PartialEq, Eq)]
enum GcOption {
    Collect,
    Count,
    Other,
}

/// The option as `luaL_optstring` reads it: nil is `"collect"`, a number is its string form (never an option), and a
/// string ends at its first NUL, as C compares it. Only the first [`OPTION_PREFIX`] bytes are looked at, borrowed.
fn collect_option(option: &[u8]) -> GcOption {
    let prefix = &option[..option.len().min(OPTION_PREFIX)];
    match prefix.split(|&byte| byte == 0).next() {
        Some(b"collect") => GcOption::Collect,
        Some(b"count") => GcOption::Count,
        _ => GcOption::Other,
    }
}

/// `collectgarbage(option)`, the option read by [`collect_option`].
fn collect_garbage(
    lua: &Lua,
    gcinfo: &mlua::Function,
    option: &Value,
) -> crate::lute::LuteResult<mlua::Variadic<f64>> {
    let option = match option {
        Value::Nil => GcOption::Collect,
        Value::String(option) => collect_option(&option.as_bytes()),
        Value::Integer(_) | Value::Number(_) => GcOption::Other,
        other => return Err(crate::lute::type_error(Some(other), 1, "collectgarbage", "string")),
    };
    let collects = lua.app_data_ref::<Collects>().is_some();
    match option {
        GcOption::Count => Ok(mlua::Variadic::from_iter([gcinfo.call::<f64>(())?])),
        GcOption::Collect if collects => {
            lua.gc_collect()?;
            Ok(mlua::Variadic::new())
        }
        _ => Err(crate::lute::LuteError::Located(
            (if collects { COLLECT_OR_COUNT } else { COUNT_ONLY }).to_owned(),
        )),
    }
}

/// Lets this engine's `collectgarbage` run a collection, and the engine of each `@neoc/thread` worker it starts
/// (decision 038). [`package::make_engine`](crate::package::make_engine) calls it: `neoc run`, its workers and the
/// engine an executable runs collect. An engine built from [`make_bare_engine`] alone only counts. Call it once, after
/// the worker factory is set ([`set_worker_engine`]).
pub fn allow_collection(lua: &Lua) {
    lua.set_app_data(Collects);
    let Some(factory) = worker_engine(lua) else {
        // coverage-unit-only: only an embedder's own engine has no worker factory here; every engine the neoc binary builds has one (`package::install` sets it before `package::make_engine` calls this). Unit test: `engine::tests::a_bare_engine_only_counts_until_collection_is_allowed`
        return;
    };
    set_worker_engine(
        lua,
        Arc::new(move |life| {
            let worker = factory(life)?;
            allow_collection(&worker);
            Ok(worker)
        }),
    );
}

/// Publishes mlua's array metatable under [`neoc_abi::ARRAY_METATABLE`]. A native module links its own mlua, whose
/// array metatable is another table, so without this an empty array the host built (a JSON `[]`) reaches the module
/// as an empty table it cannot tell from `{}`.
fn publish_array_metatable(lua: &Lua) -> mlua::Result<()> {
    use mlua::LuaSerdeExt as _;
    lua.set_named_registry_value(neoc_abi::ARRAY_METATABLE, lua.array_metatable())
}

/// Every string shares one metatable (`{ __index = string }`) that `getmetatable("")` returns. Locking it makes
/// `getmetatable("")` return the lock value, so a script cannot reach and change the shared `string` table.
fn lock_string_metatable(lua: &Lua) -> mlua::Result<()> {
    if let Some(meta) = lua.type_metatable::<mlua::LuaString>() {
        meta.raw_set("__metatable", "locked")?;
    }
    Ok(())
}

fn strip_unsafe_globals(lua: &Lua) -> mlua::Result<()> {
    let globals = lua.globals();
    for path in STRIPPED_GLOBALS {
        match path.split_once('.') {
            None => globals.raw_set(*path, Value::Nil)?,
            Some((table, key)) => {
                if let Value::Table(t) = globals.raw_get::<Value>(table)? {
                    t.raw_set(key, Value::Nil)?;
                }
            }
        }
    }
    Ok(())
}

/// Loads script source as a text-only chunk. Luau's loader does not verify bytecode, so every entry point that runs
/// script-supplied source goes through here and refuses binary chunks. A leading byte-order mark is dropped and a
/// first line that starts with `#` (a shebang) is blanked with its newline kept, so line numbers do not move.
#[track_caller]
pub fn load_source<'a>(lua: &Lua, source: impl AsChunk + 'a) -> Chunk<'a> {
    lua.load(Prepared(source)).set_mode(ChunkMode::Text)
}

/// `source` without a leading byte-order mark, and with a first line that starts with `#` emptied.
#[must_use]
fn prepare_script(source: &[u8]) -> std::borrow::Cow<'_, [u8]> {
    let without_bom = source.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(source);
    if without_bom.first() == Some(&b'#') {
        let rest =
            without_bom.iter().position(|&b| b == b'\n').map_or(&[][..], |newline| &without_bom[newline..]);
        return std::borrow::Cow::Owned(rest.to_vec());
    }
    std::borrow::Cow::Borrowed(without_bom)
}

/// A chunk source passed through [`prepare_script`].
struct Prepared<S>(S);

impl<S: AsChunk> AsChunk for Prepared<S> {
    fn name(&self) -> Option<String> {
        self.0.name()
    }

    fn environment(&self, lua: &Lua) -> mlua::Result<Option<mlua::Table>> {
        self.0.environment(lua)
    }

    fn mode(&self) -> Option<ChunkMode> {
        self.0.mode()
    }

    fn source<'a>(&self) -> std::io::Result<std::borrow::Cow<'a, [u8]>>
    where
        Self: 'a,
    {
        Ok(match self.0.source()? {
            std::borrow::Cow::Borrowed(bytes) => prepare_script(bytes),
            std::borrow::Cow::Owned(bytes) => std::borrow::Cow::Owned(prepare_script(&bytes).into_owned()),
        })
    }
}

/// Luau bytecode for `return 7`, as the text the script-facing loaders take. Compiled with the debug level at 0 it
/// has no debug info or chunk name, and every byte is below 0x80, so it survives the `String` conversion
/// script-facing loaders apply. The fixture of the text-only loader tests: Luau's bytecode is not verified when it
/// is loaded.
#[cfg(test)]
pub(crate) fn luau_bytecode() -> String {
    let bytes = mlua::chunk::Compiler::new().set_debug_level(0).compile("return 7").expect("compile");
    assert!(bytes[0] != 0, "a chunk starting with 0 is the compiler's error marker");
    String::from_utf8(bytes).expect("the bytecode of `return 7` is ASCII")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sandbox_is_stripped_and_require_is_ours() {
        let lua = make_engine().expect("engine");
        let (load, os, close, require): (String, String, String, String) = lua
            .load("return type(loadstring), type(os), type(coroutine.close), type(require)")
            .eval()
            .expect("script");
        assert_eq!(
            (load.as_str(), os.as_str(), close.as_str(), require.as_str()),
            ("nil", "table", "function", "function")
        );
    }

    /// The frozen copy of the built-ins the host's own Luau runs on has the `coroutine.close` that tells the
    /// scheduler, the one the script gets, not Luau's own.
    #[test]
    fn the_frozen_built_ins_close_threads_through_the_scheduler() {
        let lua = make_engine().expect("engine");
        let close = |table: mlua::Table| -> mlua::Function {
            table.get::<mlua::Table>("coroutine").and_then(|coroutine| coroutine.get("close")).expect("close")
        };
        let (script, frozen) = (close(lua.globals()), close(built_ins(&lua).expect("built-ins")));
        assert_eq!(script, frozen);
        assert_eq!(frozen.info().source.as_deref(), Some("=coroutine.close"), "the wrapper, not Luau's own");
    }

    /// The globals and libraries Lute's runtime offers are there, and what Lute does not offer is not.
    #[test]
    fn the_built_ins_are_lutes() {
        let lua = make_engine().expect("engine");
        let (present, absent): (String, String) = lua
            .load(
                r#"
                local present, absent = {}, {}
                for _, name in { "os", "debug", "vector", "integer", "utf8", "buffer", "bit32", "gcinfo",
                    "newproxy", "typeof" } do
                    if _G[name] ~= nil then table.insert(present, name) end
                end
                for _, name in { "load", "loadstring", "dofile", "loadfile", "getfenv", "setfenv", "module",
                    "io" } do
                    if _G[name] ~= nil then table.insert(absent, name) end
                end
                if string.dump ~= nil then table.insert(absent, "string.dump") end
                return table.concat(present, ","), table.concat(absent, ",")
                "#,
            )
            .eval()
            .expect("script");
        assert_eq!(present, "os,debug,vector,integer,utf8,buffer,bit32,gcinfo,newproxy,typeof");
        assert_eq!(absent, "", "Lute has none of these");
        let collect: String = lua.load("return typeof(collectgarbage)").eval().expect("script");
        assert_eq!(collect, "function", "neoc's own, beyond Lute (decision 038)");

        let (clock, traceback, length, kilobytes): (f64, String, f64, f64) = lua
            .load(
                "return os.clock(), debug.traceback('here'), vector.magnitude(vector.create(3, 4, 0)), gcinfo()",
            )
            .eval()
            .expect("script");
        assert!(clock >= 0.0 && kilobytes > 0.0);
        assert!(traceback.starts_with("here"), "{traceback}");
        assert!((length - 5.0).abs() < 1e-6);
    }

    /// `collectgarbage` of `neoc run`'s engine has Luau's command-line options (decision 038): a collection by default
    /// and for `"collect"`, returning nothing; the heap in whole KiB for `"count"`; anything else refused in its words.
    #[test]
    fn collectgarbage_collects_and_counts() {
        let lua = make_engine().expect("engine");
        let (none, collected, count, gcinfo): (usize, usize, f64, f64) = lua
            .load(
                "return select('#', collectgarbage()), select('#', collectgarbage('collect')), collectgarbage('count'), gcinfo()",
            )
            .eval()
            .expect("script");
        assert_eq!((none, collected), (0, 0));
        let freed: (bool, bool, bool) = lua
            .load(
                r#"
                local weak = setmetatable({}, { __mode = "v" })
                local function keepWeakly() weak.value = {} end
                keepWeakly()
                local before = weak.value ~= nil
                collectgarbage()
                local byDefault = weak.value == nil
                keepWeakly()
                collectgarbage("collect")
                return before, byDefault, weak.value == nil
                "#,
            )
            .eval()
            .expect("script");
        assert_eq!(freed, (true, true, true), "what nothing refers to is freed by a collection");
        assert!(
            count > 0.0 && count.fract() == 0.0 && (count - gcinfo).abs() <= 1.0,
            "{count} KiB, gcinfo {gcinfo}"
        );
        let refused: Vec<String> = lua
            .load(
                r#"
                local said = {}
                for _, option in { "step", 1, 2.5, true, {}, "count\0more", "collect\0more", "" } do
                    local ok, err = pcall(collectgarbage, option)
                    table.insert(said, if ok then "ok" else err)
                end
                return said
                "#,
            )
            .eval()
            .expect("script");
        let wrong = "collectgarbage must be called with 'count' or 'collect'";
        assert_eq!(
            refused,
            [
                wrong,
                wrong,
                wrong,
                "invalid argument #1 to 'collectgarbage' (string expected, got boolean)",
                "invalid argument #1 to 'collectgarbage' (string expected, got table)",
                "ok",
                "ok",
                wrong,
            ]
        );
    }

    /// The option is read from a borrowed prefix: a longer string is told apart at the byte after `"collect"`, and a
    /// NUL ends it, as C compares it.
    #[test]
    fn the_option_is_read_as_c_reads_it() {
        for (option, read) in [
            (&b"collect"[..], GcOption::Collect),
            (b"count", GcOption::Count),
            (b"collect\0and more", GcOption::Collect),
            (b"count\0", GcOption::Count),
            (b"collectX", GcOption::Other),
            (b"collected garbage", GcOption::Other),
            (b"countdown", GcOption::Other),
            (b"coun", GcOption::Other),
            (b"", GcOption::Other),
            (b"\0count", GcOption::Other),
        ] {
            assert_eq!(collect_option(option), read, "{:?}", String::from_utf8_lossy(option));
        }
    }

    /// An engine built from [`make_bare_engine`] alone (a `NeoCloud` app) only counts, and so do its workers; one
    /// [`allow_collection`] allowed collects, and so do the workers it starts (decision 038).
    #[test]
    fn a_bare_engine_only_counts_until_collection_is_allowed() {
        let lua = make_bare_engine().expect("engine");
        let said = |lua: &Lua| -> (bool, String, f64) {
            lua.load(
                r"
                local ok, err = pcall(collectgarbage)
                local okc, errc = pcall(collectgarbage, 'collect')
                assert(ok == okc and err == errc)
                return ok, if ok then '' else err, collectgarbage('count')
                ",
            )
            .eval()
            .expect("script")
        };
        let (ok, err, count) = said(&lua);
        assert!(!ok && count > 0.0);
        assert_eq!(err, "collectgarbage must be called with 'count'");

        let worker_of = |lua: &Lua| worker_engine(lua).expect("factory")(Life::new()).expect("worker");
        set_worker_engine(&lua, Arc::new(|_| make_bare_engine()));
        assert!(!said(&worker_of(&lua)).0, "a worker of a counting engine only counts");
        allow_collection(&lua);
        assert!(said(&lua).0, "allowed, it collects");
        assert!(said(&worker_of(&lua)).0, "and so do its workers");

        let unset = make_bare_engine().expect("engine");
        allow_collection(&unset);
        assert!(said(&unset).0 && worker_engine(&unset).is_none(), "no factory to pass it on to");
    }

    /// As in Lute: a library field or `_G` refuses a write, a script's own global shadows the built-in, and the host
    /// can still set a global after the engine is made.
    #[test]
    fn the_built_ins_are_read_only_as_in_lute() {
        let lua = make_engine().expect("engine");
        for write in
            ["string.extra = 1", "_G.extra = 1", "math.pi = 3", "os.time = nil", "table.insert = print"]
        {
            let error = lua.load(write).exec().expect_err(write).to_string();
            assert!(error.contains("readonly"), "{write}: {error}");
        }
        let (mine, printed): (i64, String) = lua
            .load("mine = 7; local p = print; print = 'shadowed'; local s = print; print = p; return mine, s")
            .eval()
            .expect("a script's own globals");
        assert_eq!((mine, printed.as_str()), (7, "shadowed"));

        lua.globals().set("from_host", 1).expect("the host sets a global");
        let from_host: i64 = lua.load("return from_host").eval().expect("script");
        assert_eq!(from_host, 1);
    }

    /// `package` is Lua's and stays the script's to change; Lute has none.
    #[test]
    fn package_stays_writable() {
        let lua = make_engine().expect("engine");
        let path: String =
            lua.load("package.path = './?.lua'; package.preload.mine = function() return 1 end; return package.path")
                .eval()
                .expect("script");
        assert_eq!(path, "./?.lua");
    }

    /// A bare engine is not made read-only: its embedder sets it up first (`NeoCloud` keeps its libraries writable and
    /// its string metatable locked).
    #[test]
    fn a_bare_engine_stays_writable_until_its_embedder_says() {
        let lua = make_bare_engine().expect("engine");
        let (meta, extra): (String, i64) =
            lua.load("string.extra = 1; return getmetatable(''), string.extra").eval().expect("script");
        assert_eq!((meta.as_str(), extra), ("locked", 1));
        make_read_only(&lua).expect("read-only");
        assert!(lua.load("string.extra = 2").exec().is_err());
    }

    /// A native module finds the host's array metatable in the registry, and it is the one the host's arrays carry.
    #[test]
    fn the_array_metatable_is_published_for_native_modules() {
        use mlua::LuaSerdeExt as _;
        let lua = make_bare_engine().expect("engine");
        let published: mlua::Table = lua.named_registry_value(neoc_abi::ARRAY_METATABLE).expect("published");
        assert_eq!(published, lua.array_metatable());
        let empty = lua.to_value(&Vec::<u8>::new()).expect("empty array");
        let mlua::Value::Table(empty) = empty else { panic!("an array is a table") };
        assert_eq!(empty.metatable(), Some(published));
    }

    /// The registry a worker engine is given is the one its work joins.
    #[test]
    fn a_worker_engine_joins_the_life_it_is_given() {
        let life = Life::new();
        let full = make_engine().expect("engine");
        let worker = worker_engine(&full).expect("worker engine")(life.clone()).expect("worker");
        life.shutdown();
        assert!(Life::of(&worker).is_closed());
        assert!(!Life::of(&full).is_closed());
    }

    #[test]
    fn assert_returns_every_argument_and_keeps_string_messages() {
        let lua = make_engine().expect("engine");
        let (a, b, c, count): (i64, String, bool, i64) = lua
            .load(
                r##"local a, b, c = assert(1, "two", false) return a, b, c, select("#", assert(1, nil, 3))"##,
            )
            .eval()
            .expect("script");
        assert_eq!((a, b.as_str(), c, count), (1, "two", false, 3));

        let (message, default, falsy, none): (String, String, String, bool) = lua
            .load(
                r#"
                local _, message = pcall(assert, false, "it broke")
                local _, default = pcall(assert, nil)
                local _, falsy = pcall(assert, false, nil, "ignored")
                local none = pcall(assert)
                return message, default, falsy, none
                "#,
            )
            .eval()
            .expect("script");
        // called by `pcall`, a native function, there is no caller's position to add, as in Luau
        assert_eq!(message, "it broke");
        assert_eq!(default, "assertion failed!");
        assert_eq!(falsy, "assertion failed!");
        assert!(!none, "assert() with no value is refused");

        // called by Luau code, a string or number message (or none) carries the caller's position, as Luau's does;
        // any other value is raised as it is
        let (located, number, plain, kept): (String, String, String, bool) = lua
            .load(
                r#"
                local function check(v) assert(v, "assertion msg") end
                local _, located = pcall(check, false)
                local _, number = pcall(function() assert(false, 42) end)
                local _, plain = pcall(function() assert(nil) end)
                local typed = { kind = "NotFound" }
                local _, raised = pcall(function() assert(false, typed) end)
                return located, number, plain, raised == typed
                "#,
            )
            .set_name("@./main.luau")
            .eval()
            .expect("script");
        assert_eq!(located, "./main.luau:2: assertion msg");
        assert_eq!(number, "./main.luau:4: 42");
        assert_eq!(plain, "./main.luau:5: assertion failed!");
        assert!(kept, "a typed error is raised as it is");
    }

    #[test]
    fn the_string_metatable_is_read_only_as_in_lute() {
        let lua = make_engine().expect("engine");
        let same: bool = lua.load("return getmetatable('').__index == string").eval().expect("script");
        assert!(same, "getmetatable('') gives the string metatable, as in Lute");
        let error = lua.load("getmetatable('').__index = {}").exec().expect_err("read-only").to_string();
        assert!(error.contains("readonly"), "{error}");
    }

    #[test]
    fn a_shebang_and_a_bom_are_dropped_and_line_numbers_stay() {
        assert_eq!(&*prepare_script(b"#!/usr/bin/env neoc\nreturn 1"), b"\nreturn 1");
        assert_eq!(&*prepare_script(b"\xEF\xBB\xBFreturn 1"), b"return 1");
    }

    #[test]
    fn binary_chunks_are_refused() {
        let lua = make_engine().expect("engine");
        assert!(load_source(&lua, &b"\x03\x01garbage"[..]).exec().is_err());
        let err = load_source(&lua, luau_bytecode()).exec().expect_err("bytecode").to_string();
        assert!(err.contains("binary"), "{err}");
    }
}
