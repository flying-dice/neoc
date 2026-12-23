//! `package` and `require`, as the Lua 5.1 manual's §5.3 "Modules" has them, once, for every engine neoc makes.
//!
//! - `package.loaded`: the modules loaded so far, by name. `require(name)` returns `package.loaded[name]` when it is
//!   there, and otherwise asks each of `package.loaders`, in order, for a loader of `name`: a function (which
//!   `require` calls with `name`; what it returns is stored in `package.loaded`, or `true` when it returns nothing and
//!   stored nothing), or a string saying why not. When no loader has one, the error lists what each said.
//! - `package.loaders`: the preload loader (`package.preload[name]`) and the Lua loader (files, by `package.path`).
//!   There is no `package.cpath` and no lookup of a native library by a bare name: a native library is a module of
//!   require-by-string, reached through a `.luaurc` alias or a relative path (decision 033). A bare name no loader
//!   finds says how to add the alias, in case it is a library, where libraries can load at all. Neither `LUA_CPATH`
//!   nor anything a script does brings the C or all-in-one loader back: they are gone (NEOC-728).
//! - `package.path` starts from `LUA_PATH` (a `;;` in the value stands for the default, see
//!   [`resolve`](crate::resolve)); a script may assign it, and the Lua loader uses what it holds then.
//! - `package.loadlib` (a library by its path) and `package.seeall`.
//!
//! The runtime's own modules are the `@neoc` mount of Luau's require-by-string (`@neoc/fs`, see
//! [`luau_require`](crate::luau_require)), not entries of `package.preload`. Where `require` finds files
//! is the [`ModuleSource`] of the [`PackageConfig`]; whether a built-in module or a native library may be loaded is the
//! [`RequirePolicy`]'s, asked as the entry is about to load and never when a name is only looked up. Files the Lua
//! loader finds run on the script's globals, shared as Lua 5.1 shares them between a script and its modules (a module
//! required by path gets a global table of its own in a read-only engine, see [`luau_require`](crate::luau_require)).
//! A module may yield at its top level (wait for a file or a timer): `require` is Luau code that hands a path to Luau's
//! require-by-string, and calls the loader the Lua 5.1 searchers find for a name, with Luau calls. (Lute v1.0.0 refuses
//! a module that yields, "module can not yield"; neoc allows it while the Lute scoreboard's driver loads test files
//! with `require`.) Two threads that require the same module while its top level waits share that one run and its
//! result ([`ONCE`]). Embedders can install a yielding require of their own.

use ::std::collections::HashMap;
use ::std::sync::atomic::{AtomicU8, Ordering};
use ::std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::fmt::Write as _;

use mlua::{Function, IntoLua, Lua, MultiValue, Table, Value};

use crate::engine::{install_runtime_state, load_source, make_bare_engine, make_read_only, own_chunk};
use crate::modules::{
    CallSite, Hint, NotFound, PolicyHandle, RequirePolicy, call_site, closest, entries, permission_denied,
    policy,
};
use crate::resolve::{
    DEFAULT_PATH, MemorySource, ModuleSource, NativeLoader, expand, initial_path, luaopen_symbol, normalize,
    not_a_file_name, templates,
};

/// The names of the libraries the engine opens, which `package.loaded` holds from the start.
const OPENED: &[&str] =
    &["coroutine", "table", "string", "utf8", "math", "bit32", "buffer", "os", "debug", "vector", "integer"];

/// What an engine's `package` is made of. The default offers every built-in module, reads no files and loads no
/// native libraries; the embedder says where files come from and whether native code may load.
#[derive(Clone)]
pub struct PackageConfig {
    /// The built-in modules `package.preload` offers, and Lute's native modules `require` reaches at `@lute`, by their
    /// `@lute/` names (`None`: every one the program links).
    pub allowed: Option<Vec<String>>,
    /// Asked before a built-in module or a native library loads. `None` offers everything.
    pub policy: Option<Arc<dyn RequirePolicy>>,
    /// Where the Lua loader reads files from; `./` in `package.path` is this source's root.
    pub source: Arc<dyn ModuleSource>,
    /// What native libraries are opened with; with none, no library is ever found.
    pub native: Option<Arc<dyn NativeLoader>>,
    /// The value of `LUA_PATH`, for an embedder that carries its own environment; `None` reads the process's.
    pub lua_path: Option<String>,
    /// Whether the native modules' async runtimes run on this program's threads ([`neoc_abi::Threads`]). Without it
    /// each module starts threads of its own.
    pub threads: bool,
}

impl Default for PackageConfig {
    fn default() -> Self {
        Self {
            allowed: None,
            policy: None,
            source: Arc::new(MemorySource::default()),
            native: None,
            lua_path: None,
            threads: false,
        }
    }
}

impl PackageConfig {
    /// Offers only the built-in modules named in `allowed`, and only the native modules at `@lute` it names by their
    /// `@lute/` names (`@lute/process`).
    #[must_use]
    pub fn allowing(mut self, allowed: &[&str]) -> Self {
        self.allowed = Some(allowed.iter().map(|name| (*name).to_owned()).collect());
        self
    }

    /// Asks `policy` before a built-in module or a native library loads.
    #[must_use]
    pub fn policed(mut self, policy: Arc<dyn RequirePolicy>) -> Self {
        self.policy = Some(policy);
        self
    }

    /// Reads Luau files from `source`.
    #[must_use]
    pub fn reading(mut self, source: Arc<dyn ModuleSource>) -> Self {
        self.source = source;
        self
    }

    /// Opens native libraries with `native`.
    #[must_use]
    pub fn loading_native(mut self, native: Arc<dyn NativeLoader>) -> Self {
        self.native = Some(native);
        self
    }

    /// Lends the native modules this program's threads. An app then waits behind what the others compute, so it is not
    /// for a program whose apps must not feel each other.
    #[must_use]
    pub const fn lending_threads(mut self) -> Self {
        self.threads = true;
        self
    }

    /// The initial `package.path`: `LUA_PATH` (a `;;` in it is the default) or the default.
    #[must_use]
    pub fn path(&self) -> String {
        let variable = self.lua_path.clone().or_else(|| ::std::env::var("LUA_PATH").ok());
        initial_path(variable.as_deref(), DEFAULT_PATH)
    }
}

/// The engine `config` describes: the curated standard library, the runtime's state, and `package` and `require`,
/// with `collectgarbage` allowed to collect ([`allow_collection`](crate::engine::allow_collection)) and the built-ins
/// then made read-only as Lute has them ([`make_read_only`]). A worker the script starts
/// (`@neoc/thread`) is built the same way.
///
/// # Errors
/// Fails when the engine or a module cannot be set up.
pub fn make_engine(life: crate::Life, config: &PackageConfig) -> mlua::Result<Lua> {
    let lua = make_writable_engine(life, config)?;
    crate::engine::allow_collection(&lua);
    make_read_only(&lua)?;
    crate::moved::publish(&lua)?;
    Ok(lua)
}

/// [`make_engine`] with its built-ins left writable: what [`install`] builds a worker with, made read-only afterwards
/// only when its parent is ([`make_read_only`] says so to the worker factory).
fn make_writable_engine(life: crate::Life, config: &PackageConfig) -> mlua::Result<Lua> {
    let lua = make_bare_engine()?;
    install_runtime_state(&lua, life)?;
    install(&lua, config)?;
    Ok(lua)
}

/// Installs `package` and `require` as `config` says, and makes the engine of a `@neoc/thread` worker the script starts
/// the same: offered the same, and with built-ins writable or read-only as this engine's are (a worker is made
/// read-only when this engine is, by [`make_read_only`]).
///
/// # Errors
/// Fails when Luau is out of memory. A module that cannot be built fails the `require` of it.
pub fn install(lua: &Lua, config: &PackageConfig) -> mlua::Result<()> {
    if let Some(policy) = &config.policy {
        lua.set_app_data(PolicyHandle(policy.clone()));
    }
    #[cfg(unix)]
    if config.threads {
        crate::threads::publish(lua)?;
    }
    let package = lua.create_table()?;
    let loaded = lua.create_table()?;
    let globals = lua.globals();
    loaded.raw_set("_G", globals.clone())?;
    for name in OPENED {
        let library: Value = globals.raw_get(*name)?;
        if !library.is_nil() {
            loaded.raw_set(*name, library)?;
        }
    }
    package.raw_set("loaded", loaded.clone())?;
    let built_ins = built_ins(lua, config)?;
    // a built-in module with a namespaced name (an embedder's `neocloud:http`) is still required by that name, through
    // `package.preload`; neoc's own (`@neoc/fs`) are the resolver's `@neoc` mount
    let preload = lua.create_table()?;
    for pair in built_ins.pairs::<String, Function>() {
        let (name, entry) = pair?;
        if !crate::modules::is_scoped(&name) {
            preload.raw_set(name, entry)?;
        }
    }
    lua.set_named_registry_value(BUILT_INS, built_ins)?;
    package.raw_set("preload", preload)?;
    package.raw_set("path", config.path())?;
    let loaders = lua.create_table()?;
    let natives = Arc::new(Natives { native: config.native.clone(), policy: config.policy.clone() });
    let preload_loader = preload_loader(lua, &package)?;
    lua.set_named_registry_value(PRELOAD_LOADER, &preload_loader)?;
    lua.set_named_registry_value(PRELOAD_PACKAGE, &package)?;
    loaders.raw_push(preload_loader)?;
    loaders.raw_push(lua_loader(lua, &package, config.source.clone())?)?;
    // a bare name reaches no library (decision 033): say how to reach one, where libraries can load at all
    lua.set_named_registry_value(ALIAS_ADVICE, natives.native.is_some())?;
    package.raw_set("loaders", loaders)?;
    package.raw_set("loadlib", loadlib(lua, &natives)?)?;
    package.raw_set("seeall", seeall(lua, globals.clone())?)?;
    let caller = crate::luau_require::Caller::default();
    let by_path = lua.create_require_function(
        crate::luau_require::LuteRequirer::new(config.source.clone())
            .finding_libraries(natives.clone())
            .offering(config.allowed.as_deref())
            .noting(caller.clone()),
    )?;
    lua.set_app_data(ByPath(by_path.clone()));
    let (once, wrap) = once(lua)?;
    lua.set_app_data(RequireOnce(wrap));
    globals.raw_set("require", require(lua, &package, loaded, by_path, caller, once)?)?;
    globals.raw_set("package", package)?;
    let config = config.clone();
    crate::engine::set_worker_engine(lua, Arc::new(move |life| make_writable_engine(life, &config)));
    Ok(())
}

/// The registry key of the loaders of the built-in modules offered, by name (`@neoc/fs`): out of the script's reach.
const BUILT_INS: &str = "neoc.package.built_ins";

/// The registry key of the preload loader neoc made, so `require` knows that loader's word (the hint) from the others'
/// by which loader said it, not by what it said.
const PRELOAD_LOADER: &str = "neoc.package.preload_loader";

/// The registry key of the `package` that loader was made with, whose `preload` it reads, whichever `package` the
/// `require` that asks it was given.
const PRELOAD_PACKAGE: &str = "neoc.package.preload_package";

/// Whether a bare name no loader found is told how to reach a native library through an alias: where libraries can
/// load.
const ALIAS_ADVICE: &str = "neoc.package.alias_advice";

/// The loader of the built-in module `name` (`@neoc/fs`) the engine offers, which the `@neoc` mount of the resolver
/// calls: it asks the policy, then gives the module's one table. `None` when the engine does not offer it.
pub(crate) fn built_in(lua: &Lua, name: &str) -> Option<Function> {
    lua.named_registry_value::<Option<Table>>(BUILT_INS)
        .ok()
        .flatten()?
        .raw_get::<Option<Function>>(name)
        .ok()
        .flatten()
}

/// The registry key of the modules that are not written in Luau, as weak keys.
const NATIVE: &str = "neoc.native_modules";

/// Notes that `module` is not written in Luau: in another VM it is made again, where a Luau module is taken along.
pub(crate) fn note_native<T: IntoLua>(lua: &Lua, module: T) -> mlua::Result<Value> {
    let module = module.into_lua(lua)?;
    if matches!(module, Value::Table(_) | Value::Function(_) | Value::UserData(_)) {
        let noted = if let Some(noted) = lua.named_registry_value::<Option<Table>>(NATIVE)? {
            noted
        } else {
            let (noted, weak) = (lua.create_table()?, lua.create_table()?);
            weak.raw_set("__mode", "k")?;
            noted.set_metatable(Some(weak))?;
            lua.set_named_registry_value(NATIVE, &noted)?;
            noted
        };
        noted.raw_set(&module, true)?;
    }
    Ok(module)
}

fn is_native(lua: &Lua, module: &Value) -> mlua::Result<bool> {
    let noted = lua.named_registry_value::<Option<Table>>(NATIVE)?;
    match noted {
        Some(noted) if !module.is_nil() => Ok(noted.raw_get::<Option<bool>>(module)?.is_some()),
        _ => Ok(false),
    }
}

/// One loader for each built-in module offered, by name. The policy is asked when the loader runs, which is when a
/// `require` loads the module. The module's table is built then too, once for the engine: building all of them was most
/// of what an engine cost to make, and a script requires a few.
fn built_ins(lua: &Lua, config: &PackageConfig) -> mlua::Result<Table> {
    let preload = lua.create_table()?;
    let offered = entries().filter(|entry| {
        config.allowed.as_ref().is_none_or(|allowed| allowed.iter().any(|name| name == entry.name))
    });
    for entry in offered {
        let (name, install, policy) = (entry.name, entry.install, config.policy.clone());
        let built = std::sync::OnceLock::new();
        let loader = lua.create_function(move |lua, _modname: Value| {
            if let Some(policy) = &policy {
                let site = call_site(lua);
                policy.permit(name, &site).map_err(|reason| permission_denied(name, &site, &reason))?;
            }
            if let Some(module) = built.get() {
                return Ok(Value::Table(Table::clone(module)));
            }
            let module = install(lua)?;
            note_native(lua, built.get_or_init(|| module).clone())
        })?;
        preload.raw_set(name, loader)?;
    }
    Ok(preload)
}

/// A field of `package` that must be a table, as `require` and the loaders read it each time they run.
fn table_of(package: &Table, field: &str) -> mlua::Result<Table> {
    package.get(field).map_err(|_| mlua::Error::runtime(format!("'package.{field}' must be a table")))
}

/// A field of `package` that must be a string.
fn string_of(package: &Table, field: &str) -> mlua::Result<String> {
    package.get(field).map_err(|_| mlua::Error::runtime(format!("'package.{field}' must be a string")))
}

fn message(lua: &Lua, text: &str) -> mlua::Result<Value> {
    Ok(Value::String(lua.create_string(text)?))
}

/// What the preload loader answers for a name, from one read of `package.preload` (a `package` whose `__index` gives
/// `preload` may give something else the next time).
struct PreloadAnswer {
    /// The entry, or the loader's own line saying there is none.
    value: Value,
    /// When the answer is no module (no entry, or a string saying why not): what was meant and what exists, from the same
    /// read, for `require` to carry into its [`NotFound`] with this answer.
    hint: Option<Hint>,
    /// Whether `value` is the loader's own line (`no field package.preload['x']` and the hint), which a [`NotFound`]
    /// tells as its hint rather than as a place tried.
    own: bool,
}

fn preload_answer(lua: &Lua, package: &Table, name: &str) -> mlua::Result<PreloadAnswer> {
    let preload = table_of(package, "preload")?;
    let entry: Value = preload.get(name)?;
    match entry {
        Value::Nil => {
            let hint = preload_hint(lua, &preload, name)?;
            let value = message(lua, &format!("\n\tno field package.preload['{name}']{hint}"))?;
            Ok(PreloadAnswer { value, hint: Some(hint), own: true })
        }
        Value::String(_) => {
            Ok(PreloadAnswer { value: entry, hint: Some(preload_hint(lua, &preload, name)?), own: false })
        }
        entry => Ok(PreloadAnswer { value: entry, hint: None, own: false }),
    }
}

/// Whether `require` can load a preload entry: a function, the only kind `find_loader` takes as a loader (a table
/// with `__call` is refused there, so it is not offered either).
fn callable(value: &Value) -> bool {
    matches!(value, Value::Function(_))
}

fn preload_loader(lua: &Lua, package: &Table) -> mlua::Result<Function> {
    let package = package.clone();
    lua.create_function(move |lua, name: String| {
        preload_answer(lua, &package, &name).map(|answer| answer.value)
    })
}

/// What the preload loader says was meant by a name it has no entry for, among the entries of `preload` and the
/// built-in modules offered (`@neoc/base64` for `base64`): a former built-in name's new name, or the closest names.
fn preload_hint(lua: &Lua, preload: &Table, name: &str) -> mlua::Result<Hint> {
    if let Some(now) = crate::modules::renamed(name) {
        return Ok(Hint { meant: Some(format!("{name} is now {now}")), available: None });
    }
    let offered = lua.named_registry_value::<Option<Table>>(BUILT_INS)?;
    let mut known: Vec<String> = Vec::new();
    // a preload entry is a module only when it can be called; a string there says why one is not
    let entries = preload.pairs::<String, Value>().filter_map(Result::ok);
    known.extend(entries.filter(|(_, entry)| callable(entry)).map(|(key, _)| key));
    if let Some(offered) = offered {
        known.extend(offered.pairs::<String, Value>().filter_map(|pair| pair.ok().map(|(key, _)| key)));
    }
    known.sort_unstable();
    known.dedup();
    let known: Vec<&str> = known.iter().map(String::as_str).collect();
    Ok(closest(name, &known))
}

fn lua_loader(lua: &Lua, package: &Table, source: Arc<dyn ModuleSource>) -> mlua::Result<Function> {
    let package = package.clone();
    lua.create_function(move |lua, name: String| {
        if not_a_file_name(&name) {
            return not_a_file(lua, &name);
        }
        let path = string_of(&package, "path")?;
        let mut tried = String::new();
        for template in templates(&path) {
            let file = expand(template, &name);
            let Some(bytes) = source.read(&file) else {
                let _ = write!(tried, "\n\tno file '{file}'");
                continue;
            };
            // named `@` and its path, as Lua names a file it loads, so an error reads `a/b.luau:3:`
            let named = format!("@{}", normalize(&file));
            neoc_moved::keep_source(lua, &named, &bytes)?;
            // this file and the script are on one table of globals from here on, and either may set what the other reads
            lua.globals().set_safeenv(false);
            let chunk = load_source(lua, bytes.as_slice()).set_name(named).into_function();
            return chunk.map(Value::Function).map_err(|e| {
                mlua::Error::external(format!("error loading module '{name}' from file '{file}':\n\t{e}"))
            });
        }
        message(lua, &tried)
    })
}

/// What a loader says of a name that cannot be a file: nothing for a former built-in name (`std:fs`), and for a path (a
/// name with a slash, `@neoc/fs` included), that a module name is not one.
fn not_a_file(lua: &Lua, name: &str) -> mlua::Result<Value> {
    if name.contains(['/', '\\']) {
        return message(
            lua,
            &format!("\n\t'{name}' is a path, not a module name: use dots for folders (\"a.b\" is a/b)"),
        );
    }
    Ok(Value::Nil)
}

/// What require-by-string and `loadlib` open libraries with, and who may.
pub(crate) struct Natives {
    native: Option<Arc<dyn NativeLoader>>,
    policy: Option<Arc<dyn RequirePolicy>>,
}

impl Natives {
    /// Whether the library file `file` is there for the native loader to open: nothing is, where there is no loader.
    pub(crate) fn has_library(&self, file: &str) -> bool {
        self.native.as_ref().is_some_and(|native| native.exists(file))
    }

    /// The loader of the library `file` that require-by-string found by a path or an alias, at `opened` on the file
    /// system (the path itself, or where a compiled executable's library was extracted): the permission for the library's name
    /// ([`module_of_file`], shown with `file` as the script reached it) and the native loader's opening of `opened`
    /// (the ABI check) come first, then the module's own `luaopen_<name>` is called with that name. What it returns is
    /// the value of the `require`.
    pub(crate) fn library_loader(
        self: &Arc<Self>,
        lua: &Lua,
        file: &str,
        opened: &str,
    ) -> mlua::Result<Function> {
        let (natives, file, opened) = (self.clone(), file.to_owned(), opened.to_owned());
        lua.create_function(move |lua, _: MultiValue| {
            let name = module_of_file(&file);
            natives.permit(lua, name, &file)?;
            let native = natives
                .native
                .as_ref()
                .ok_or_else(|| mlua::Error::runtime("native libraries are not available here"))?;
            match native.open(lua, &opened, &luaopen_symbol(name))? {
                Some(entry) => note_native(lua, entry.call::<Value>(name)?),
                None => Err(mlua::Error::runtime(format!("no module '{name}' in file '{file}'"))),
            }
        })
    }

    /// Whether the library `file` may load as `module`, at the `require` or `loadlib` being run.
    fn permit(&self, lua: &Lua, module: &str, file: &str) -> mlua::Result<()> {
        if let Some(policy) = &self.policy {
            let site: CallSite = call_site(lua);
            policy
                .permit_native(module, file, &site)
                .map_err(|reason| permission_denied(module, &site, &reason))?;
        }
        Ok(())
    }
}

/// The module a library file is named for: its name up to the first dot, without the `lib` cargo puts in front
/// (`libmy_lib.dylib` is `my_lib`, as `require("my_lib")` finds it through `lib?.dylib`). What is allowed for `require` covers
/// `loadlib` of the same library.
pub fn module_of_file(file: &str) -> &str {
    let name = file.rsplit('/').next().unwrap_or(file);
    let stem = name.split_once('.').map_or(name, |(stem, _)| stem);
    stem.strip_prefix("lib").filter(|module| !module.is_empty()).unwrap_or(stem)
}

/// `package.loadlib(path, funcname)`: the C function `funcname` of the library at `path`, or `nil` and why. `"*"` only
/// links the library. A library may load here only if the policy would let the module its file is named for (see
/// [`module_of_file`]).
fn loadlib(lua: &Lua, natives: &Arc<Natives>) -> mlua::Result<Function> {
    let natives = natives.clone();
    lua.create_function(move |lua, (path, symbol): (String, String)| -> mlua::Result<MultiValue> {
        let failure = |text: String, stage: &str| {
            Ok(MultiValue::from_iter([Value::Nil, message(lua, &text)?, message(lua, stage)?]))
        };
        let Some(native) = &natives.native else {
            return failure("native libraries are not available here".to_owned(), "absent");
        };
        let file = normalize(&path);
        natives.permit(lua, module_of_file(&file), &file)?;
        if symbol == "*" {
            return match native.link(&file) {
                Ok(()) => Ok(MultiValue::from_iter([Value::Boolean(true)])),
                Err(error) => failure(error.to_string(), "open"),
            };
        }
        match native.open(lua, &file, &symbol) {
            Ok(Some(function)) => Ok(MultiValue::from_iter([Value::Function(function)])),
            Ok(None) => failure(format!("undefined symbol: {symbol}"), "init"),
            Err(error) => failure(error.to_string(), "open"),
        }
    })
}

/// `package.seeall(module)`: gives `module` a metatable whose `__index` is the global environment: `globals`, the table
/// `package.loaded._G` holds and scripts see as `_G`, taken when `package` was installed. (`lua.globals()` at the call
/// is not it once the engine has been sandboxed: Luau then hands out a fresh table.)
fn seeall(lua: &Lua, globals: Table) -> mlua::Result<Function> {
    lua.create_function(move |lua, module: Table| {
        let meta = if let Some(meta) = module.metatable() {
            meta
        } else {
            let meta = lua.create_table()?;
            module.set_metatable(Some(meta.clone()))?;
            meta
        };
        meta.set("__index", globals.clone())
    })
}

/// The names being loaded now, so a module that requires itself is an error and not a loop.
#[derive(Default)]
struct Loading(Mutex<Vec<String>>);

impl Loading {
    fn enter<'a>(&'a self, name: &'a str) -> mlua::Result<LoadingModule<'a>> {
        let mut loading = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if loading.iter().any(|loading| loading == name) {
            return Err(mlua::Error::runtime(format!("loop or previous error loading module '{name}'")));
        }
        loading.push(name.to_owned());
        Ok(LoadingModule(self, name))
    }

    fn leave(&self, name: &str) {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).retain(|loading| loading != name);
    }
}

/// Luau's require-by-string for this engine, which `require` hands a path to ([`crate::luau_require`]).
#[derive(Clone)]
struct ByPath(Function);

/// The engine's `require`, Luau code (named [`REQUIRE_CHUNK`](crate::luau_require::REQUIRE_CHUNK)), so a module's top
/// level may yield (wait for a file, a timer): a path goes to Luau's require-by-string with a Luau call; for a name,
/// `lookup` gives what `package.loaded` holds, and otherwise the first thread that asks looks for the loader with the
/// Lua 5.1 searchers (`find`) and calls it from Luau, through [`ONCE`], so a thread that asks meanwhile shares that
/// search and that run. Before it hands a path over it notes the chunk that called it, which the requirer reads as the
/// requiring file.
const REQUIRE: &str = r"
local type, is_path, note, by_path, keep, lookup, find, finish, once = type, ...
local function load(name)
    return finish(name, find(name)(name))
end
return function(name)
    if type(name) == 'string' and is_path(name) then
        return keep(name, note(), by_path(name))
    end
    local found, value = lookup(name)
    if found then
        return value
    end
    return once('name:' .. name, name, name, load, name)
end
";

/// What runs a module's top level once while it may wait (Luau code): `once(key, name, label, run, ...)` runs
/// `run(...)` for the first thread that asks for `key`; another thread that asks while it runs waits for it and gets
/// its result (or its error). The thread that runs it asking again is a loop: an error for a module found by `name`,
/// a plain call for one found by path (`name` is nil), as each was before. A thread that would wait for a module whose
/// loading thread waits, through others, for it is a loop across threads: an error naming `label`, at once. A loading
/// thread that is closed or cancelled before its module's top level ends ([`abandon`]) wakes the threads waiting for
/// it with an error, and the next `require` loads the module again. `wrap(key, label, run)` is `run` behind `once`,
/// for the loaders of modules found by path. A module found by path that raises has its own frames written after its
/// message ([`report::module_error`](crate::report::module_error)), as Lute's `require` writes them; a table it raises
/// is passed on as it is, and its frames are kept with that load (`entry.trace`), after those of the modules it passed
/// on, as are those a module found by name passes on ([`report::passed_on`](crate::report::passed_on)). Every error is
/// raised to the thread that asked through [`FAIL`], with the frames of the load that failed, if any.
const ONCE: &str = r"
local running, status, pcall, xpcall, error, setmetatable, signal, fire, wait, abandoned, module_error, passed_on, raised, fail =
    coroutine.running, coroutine.status, pcall, xpcall, error, setmetatable, ...
-- what stands for the main thread, which `coroutine.running` gives as nil
local MAIN = {}
-- the modules being loaded now, by key: the thread that runs each and its signal, then how it ended
local loading = {}
-- the module each thread waits for now (a thread collected meanwhile waits for nothing)
local waiting = setmetatable({}, { __mode = 'k' })
-- the thread loading it was let go before it ended
local function gone(entry)
    return entry.ok == nil
        and (abandoned(entry.signal) or (entry.thread ~= MAIN and status(entry.thread) == 'dead'))
end
local function settle(key, entry, ok, ...)
    if loading[key] == entry then
        loading[key] = nil
    end
    entry.ok, entry.result = ok, (...)
    fire(entry.signal)
    if ok then
        return ...
    end
    fail(entry.thread, entry.result, entry.trace)
end
-- whether the thread loading `entry` waits, through the threads it waits for, for `me`
local function loops(entry, me)
    local seen, owner = {}, entry.thread
    while owner ~= nil and not seen[owner] do
        if owner == me then
            return true
        end
        seen[owner] = true
        local next = waiting[owner]
        -- a module that has settled is waited for no longer, even by a thread that has not run again yet
        owner = if next ~= nil and next.ok == nil and not gone(next) then next.thread else nil
    end
    return false
end
local function once(key, name, label, run, ...)
    local me = running() or MAIN
    local entry = loading[key]
    if entry ~= nil and gone(entry) then
        loading[key], entry = nil, nil
    end
    if entry ~= nil and entry.thread == me then
        if name ~= nil then
            fail(me, `loop or previous error loading module '{label}'`)
        end
        return run(...)
    end
    if entry ~= nil then
        if loops(entry, me) then
            fail(me, `loop or previous error loading module '{label}'`)
        end
        waiting[me] = entry
        -- whatever the wait ends with, this thread waits for the module no longer
        local waited, why = pcall(wait, entry.signal)
        waiting[me] = nil
        if not waited then
            fail(me, why)
        end
        if entry.ok == nil then
            if loading[key] == entry then
                loading[key] = nil
            end
            fail(me, `module '{label}' was not loaded: the thread loading it was closed or cancelled`)
        end
        if entry.ok then
            return entry.result
        end
        -- the failure of the load this thread waited for, with that load's frames
        fail(me, entry.result, entry.trace)
    end
    entry = { thread = me, signal = signal() }
    loading[key] = entry
    if name == nil then
        -- a module found by path: its error gets its own frames after the message, as Lute's `require` adds them; a
        -- table keeps them with this load (after those of a module whose failure it passes on)
        return settle(key, entry, xpcall(run, function(e)
            local value, trace = module_error(e, raised[me])
            entry.trace = trace
            return value
        end, ...))
    end
    -- a module found by name: its error is left as it is, and a table it passes on keeps the frames it came with
    return settle(key, entry, xpcall(run, function(e)
        entry.trace = passed_on(e, raised[me])
        return e
    end, ...))
end
local function wrap(key, label, run)
    return function(...)
        return once(key, nil, label, run, ...)
    end
end
return once, wrap
";

/// How [`ONCE`] raises an error to the thread that asked for a module, `fail(me, value, trace)` (Luau code): `me` is
/// that thread ([`ONCE`]'s stand-in for the main thread when it is nil), `trace` the frames kept with the load that
/// failed with a table (nil for anything else). It records them for the thread in `raised`
/// ([`report::kept`](crate::report::kept)), or clears the thread's record, then raises `value` as it is. The record
/// holds the value weakly, so a value that refers to its thread (`{ co = coroutine.running() }`) does not keep the
/// thread, or the record, alive. A chunk of its own, never inlined into [`ONCE`], so this very function is always next
/// to `error` on the stack of what it raises: the engine keeps it ([`report::raiser`](crate::report::raiser))
/// and knows by its identity that an error nothing caught came from here
/// ([`report::thread_failed`](crate::report::thread_failed)).
pub(crate) const FAIL: &str = r"
local error, setmetatable, raised = error, setmetatable, ...
local weak = { __mode = 'v' }
local function fail(me, value, trace)
    raised[me] = if trace ~= nil then setmetatable({ value = value, trace = trace }, weak) else nil
    error(value, 0)
end
return fail
";

/// The `wrap` of [`ONCE`], which the requirer puts the loader of a module found by path behind.
pub(crate) struct RequireOnce(pub(crate) Function);

/// A module's top level running now, which other threads that require it wait for.
struct Loaded(Arc<LoadedInner>);

impl mlua::UserData for Loaded {}

/// How a module's top level stands: running, ended, or given up (its thread was closed or its task cancelled).
const LOADING: u8 = 0;
const SETTLED: u8 = 1;
const ABANDONED: u8 = 2;

struct LoadedInner {
    state: AtomicU8,
    notify: tokio::sync::Notify,
    /// The thread running the module's top level ([`Owners`]).
    owner: usize,
}

impl LoadedInner {
    /// Leave the running state for `to`, and wake whoever waits; nothing when it has left it already.
    fn end(&self, to: u8) {
        if self.state.compare_exchange(LOADING, to, Ordering::SeqCst, Ordering::SeqCst).is_ok() {
            self.notify.notify_waiters();
        }
    }
}

/// The module top levels running now, by the thread that runs each (the address of its Luau state): what a thread let
/// go of without ending gives up ([`abandon`]).
#[derive(Default)]
struct Owners(Mutex<HashMap<usize, Vec<Weak<LoadedInner>>>>);

impl Owners {
    fn lock(&self) -> MutexGuard<'_, HashMap<usize, Vec<Weak<LoadedInner>>>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// `thread` was let go of without ending (closed, or its task cancelled): the module top levels it was running are
/// given up, and the threads waiting for them go on, with an error ([`ONCE`]).
pub(crate) fn abandon(lua: &Lua, thread: &mlua::Thread) {
    let owner = thread.to_pointer() as usize;
    let given_up = lua
        .try_app_data_ref::<Owners>()
        .ok()
        .flatten()
        .and_then(|owners| owners.lock().remove(&owner))
        .unwrap_or_default();
    for loaded in given_up.iter().filter_map(Weak::upgrade) {
        loaded.end(ABANDONED);
    }
}

/// The `once` and `wrap` of [`ONCE`] in `lua`.
fn once(lua: &Lua) -> mlua::Result<(Function, Function)> {
    lua.set_app_data(Owners::default());
    let signal = lua.create_function(|lua, ()| {
        let owner = lua.current_thread().to_pointer() as usize;
        let inner = Arc::new(LoadedInner {
            state: AtomicU8::new(LOADING),
            notify: tokio::sync::Notify::new(),
            owner,
        });
        if let Some(owners) = lua.try_app_data_ref::<Owners>().ok().flatten() {
            owners.lock().entry(owner).or_default().push(Arc::downgrade(&inner));
        }
        lua.create_userdata(Loaded(inner))
    })?;
    let fire = lua.create_function(|lua, loaded: mlua::UserDataRef<Loaded>| {
        loaded.0.end(SETTLED);
        if let Some(owners) = lua.try_app_data_ref::<Owners>().ok().flatten() {
            let mut owners = owners.lock();
            if let Some(running) = owners.get_mut(&loaded.0.owner) {
                running.retain(|other| other.upgrade().is_some_and(|other| !Arc::ptr_eq(&other, &loaded.0)));
                if running.is_empty() {
                    owners.remove(&loaded.0.owner);
                }
            }
        }
        Ok(())
    })?;
    let abandoned = lua.create_function(|_, loaded: mlua::UserDataRef<Loaded>| {
        Ok(loaded.0.state.load(Ordering::SeqCst) == ABANDONED)
    })?;
    let wait = crate::lifecycle::async_function(
        lua,
        crate::lifecycle::Role::Wait,
        |_, loaded: mlua::AnyUserData| {
            let loaded = loaded.borrow::<Loaded>().map(|loaded| loaded.0.clone());
            async move {
                let loaded = loaded?;
                // the listener is enabled before the state is read, so an end between the two is not missed
                let notified = loaded.notify.notified();
                tokio::pin!(notified);
                notified.as_mut().enable();
                if loaded.state.load(Ordering::SeqCst) == LOADING {
                    notified.await;
                }
                Ok(())
            }
        },
    )?;
    once_with(lua, (signal, fire, wait, abandoned))
}

/// [`ONCE`] over `waits` (its `signal`, `fire`, `wait` and `abandoned`), with the engine's own handling of a module's
/// error ([`report::module_error`](crate::report::module_error), [`report::passed_on`](crate::report::passed_on),
/// [`FAIL`]).
fn once_with(
    lua: &Lua,
    waits: (Function, Function, Function, Function),
) -> mlua::Result<(Function, Function)> {
    let (signal, fire, wait, abandoned) = waits;
    let built_ins = crate::engine::built_ins(lua)?;
    let raised = crate::report::kept(lua)?;
    // named as the engine's `require`: their frames are neither a `require`'s call site nor where an error came from
    let fail = crate::report::raiser(lua, || {
        own_chunk(lua, FAIL)?
            .set_name(crate::luau_require::REQUIRE_CHUNK)
            .set_environment(built_ins.clone())
            .call(raised.clone())
    })?;
    own_chunk(lua, ONCE)?.set_name(crate::luau_require::REQUIRE_CHUNK).set_environment(built_ins).call((
        signal,
        fire,
        wait,
        abandoned,
        lua.create_function(crate::report::module_error)?,
        lua.create_function(crate::report::passed_on)?,
        raised,
        fail,
    ))
}

fn require(
    lua: &Lua,
    package: &Table,
    loaded: Table,
    by_path: Function,
    caller: crate::luau_require::Caller,
    once: Function,
) -> mlua::Result<Function> {
    let package = package.clone();
    let lookup = {
        let loaded = loaded.clone();
        lua.create_function(move |_, name: String| {
            let value: Value = loaded.get(name.as_str())?;
            Ok((value.as_boolean() != Some(false) && !value.is_nil(), value))
        })?
    };
    let find = lua.create_function(move |lua, name: String| find_loader(lua, &package, &name))?;
    let finish =
        lua.create_function(move |_, (name, value): (String, Value)| finish(value, &loaded, &name))?;
    let is_path = lua.create_function(|_, name: mlua::LuaString| {
        Ok(crate::luau_require::is_path(&name.to_string_lossy()))
    })?;
    // the chunk that called `require`: the first frame above it that is not a native function, as mlua's
    // require-by-string looks for it (level 0 is this function, 1 the Luau `require`)
    let note = lua.create_function(move |lua, ()| {
        let frame = (2..64)
            .map_while(|level| {
                lua.inspect_stack(level, |debug| {
                    let source = debug.source();
                    (source.what != "C")
                        .then(|| (source.source.map(std::borrow::Cow::into_owned), debug.function()))
                })
            })
            .flatten()
            .next();
        // and whether its code is Lute's library's, as the engine loaded it, whatever its chunk is named
        let found = frame.and_then(|(source, function)| {
            let library = crate::luau_require::is_library_code(lua, &function);
            source.map(|chunk| crate::luau_require::Noted { chunk, library })
        });
        let chunk = found.as_ref().map(|noted| noted.chunk.clone());
        *caller.lock().unwrap_or_else(PoisonError::into_inner) = found;
        Ok(chunk)
    })?;
    // how a module was asked for, for a function that captured it and is moved to another VM
    let keep = lua.create_function(|lua, (name, chunk, module): (String, Option<String>, Value)| {
        let written = !is_native(lua, &module)?;
        neoc_moved::keep_module(lua, &module, &name, chunk.as_deref().unwrap_or("@"), written)?;
        Ok(module)
    })?;
    own_chunk(lua, REQUIRE)?
        .set_name(crate::luau_require::REQUIRE_CHUNK)
        .call((is_path, note, by_path, keep, lookup, find, finish, once))
}

struct LoadingModule<'a>(&'a Loading, &'a str);

impl Drop for LoadingModule<'_> {
    fn drop(&mut self) {
        self.0.leave(self.1);
    }
}

/// Let an embedder with async host calls load local modules that can yield at their top level.
///
/// # Errors
/// Fails if the engine's package or require cannot be accessed.
pub fn install_yielding_require(lua: &Lua) -> mlua::Result<()> {
    let package: Table = lua.globals().get("package")?;
    let loaded = table_of(&package, "loaded")?;
    let loading = Arc::new(Loading::default());
    let require =
        crate::lifecycle::async_function(lua, crate::lifecycle::Role::Vm, move |lua, name: String| {
            let (package, loaded, loading) = (package.clone(), loaded.clone(), loading.clone());
            async move {
                if let Some(found) = built_in_by_name(&lua, &name) {
                    return found;
                }
                if crate::luau_require::is_path(&name) {
                    let by_path = lua.app_data_ref::<ByPath>().map(|by_path| by_path.0.clone());
                    if let Some(by_path) = by_path {
                        return by_path.call_async::<Value>(name).await;
                    }
                }
                let value: Value = loaded.get(name.as_str())?;
                if value.as_boolean() != Some(false) && !value.is_nil() {
                    return Ok(value);
                }
                let _entered = loading.enter(&name)?;
                let found = find_loader(&lua, &package, &name)?;
                finish(found.call_async(name.as_str()).await?, &loaded, &name)
            }
        })?;
    lua.globals().set("require", require)
}

/// A built-in module (`@neoc/fs`) asked of [`install_yielding_require`]'s `require`, which calls from Rust, where Luau's
/// require-by-string cannot tell the requiring file and refuses: the module as the `@neoc` mount gives it (its loader
/// asks the policy), or the mount's error for a name below `@neoc` that is no module offered. `None` for any other name.
fn built_in_by_name(lua: &Lua, name: &str) -> Option<mlua::Result<Value>> {
    let prefix = format!("@{}/", crate::modules::ALIAS);
    // the alias in any case, as Luau's navigator takes it, and as an embedder's grant checks take it
    let name = crate::modules::canonical(name);
    if !name.starts_with(&prefix) {
        return None;
    }
    if let Some(loader) = built_in(lua, &name) {
        return Some(loader.call::<Value>(name.as_ref()));
    }
    let mut known: Vec<String> =
        lua.named_registry_value::<Option<Table>>(BUILT_INS).ok().flatten().map_or_default(|offered| {
            offered.pairs::<String, Value>().filter_map(|pair| pair.ok().map(|(key, _)| key)).collect()
        });
    known.retain(|known| known.starts_with(&prefix));
    known.sort_unstable();
    let known: Vec<&str> = known.iter().map(String::as_str).collect();
    Some(Err(crate::modules::unknown_module(&name, &known)))
}

/// What to say of a bare name no loader found (`require("my_lib")`), in case it is a native library: there is no
/// lookup of a library by a bare name (decision 033), so say how to reach it through an alias or a path. Nothing for a
/// name that cannot be a file's (`@neoc/x`, `a:b`) or is a path.
fn alias_advice(name: &str) -> Option<String> {
    (!not_a_file_name(name) && !name.starts_with(['@', '.'])).then(|| {
        format!(
            "if '{name}' is a native library, it is not found by its bare name: add {{ \"aliases\": {{ \"{name}\": \
             \"./path/to/lib{name}\" }} }} to the .luaurc of your project and require(\"@{name}\"), or require it by its \
             relative path (require(\"./path/to/lib{name}\"))"
        )
    })
}

/// Finds the loader of `name` among `package.loaders`.
fn find_loader(lua: &Lua, package: &Table, name: &str) -> mlua::Result<Function> {
    let loaders = table_of(package, "loaders")?;
    // neoc's own preload loader and the `package` it was made with, read together before any searcher runs: one may
    // install another pair
    let preload = lua.named_registry_value::<Option<Function>>(PRELOAD_LOADER)?;
    let preload = preload.zip(lua.named_registry_value::<Option<Table>>(PRELOAD_PACKAGE)?);
    // all that was said, as it was said; the preload loader's hint; and the others' lines, in the order said
    let (mut said, mut hint, mut tried) = (String::new(), Hint::default(), Vec::new());
    let mut index = 1;
    loop {
        match loaders.get::<Value>(index)? {
            Value::Nil => {
                let advise = lua.named_registry_value::<Option<bool>>(ALIAS_ADVICE)?.unwrap_or(false);
                if let Some(advice) = alias_advice(name).filter(|_| advise) {
                    let _ = write!(said, "\n\t{advice}");
                    tried.push(advice);
                }
                if let Some(advice) = policy(lua).and_then(|policy| policy.not_found(name)) {
                    let _ = write!(said, "\n\t{advice}");
                    tried.push(advice);
                }
                return Err(mlua::Error::external(NotFound::searched(name, hint, tried, said)));
            }
            Value::Function(loader) => {
                // neoc's own preload loader is asked directly, so its hint comes with its answer
                let own = preload.as_ref().filter(|(preload, _)| *preload == loader);
                let answer = if let Some((_, made_with)) = own {
                    // from the `package` that loader was made with, as it reads it when it is called
                    preload_answer(lua, made_with, name)?
                } else {
                    PreloadAnswer { value: loader.call::<Value>(name)?, hint: None, own: false }
                };
                match answer.value {
                    Value::Function(module) => return Ok(module),
                    Value::String(text) => {
                        let text = text.to_string_lossy();
                        if let Some(given) = answer.hint {
                            hint = given;
                        }
                        if !answer.own {
                            tried.extend(
                                text.lines()
                                    .map(str::trim)
                                    .filter(|line| !line.is_empty())
                                    .map(str::to_owned),
                            );
                        }
                        said.push_str(&text);
                    }
                    _ => {}
                }
            }
            _ => return Err(mlua::Error::runtime(format!("'package.loaders[{index}]' must be a function"))),
        }
        index += 1;
    }
}

/// Store the loader's result, defaulting to true if the loader did not set its own entry.
fn finish(value: Value, loaded: &Table, name: &str) -> mlua::Result<Value> {
    if !value.is_nil() {
        loaded.set(name, value)?;
    }
    let stored: Value = loaded.get(name)?;
    if stored.is_nil() {
        loaded.set(name, true)?;
        return Ok(Value::Boolean(true));
    }
    Ok(stored)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// [`ONCE`], as the engine makes it, as the global `once`, on waits the script drives itself: a signal is a table,
    /// `wait` yields its coroutine until the script resumes it (and raises instead when `raise_next` is set).
    fn once_by_hand(lua: &Lua) -> mlua::Result<()> {
        let stand_ins = r"
            raise_next = false
            local function signal() return {} end
            local function fire(signal) signal.fired = true end
            local function wait(signal)
                if raise_next then
                    raise_next = false
                    error('the wait failed', 0)
                end
                coroutine.yield('waiting')
            end
            local function abandoned() return false end
            return signal, fire, wait, abandoned
        ";
        let (once, _wrap) = once_with(lua, lua.load(stand_ins).eval()?)?;
        lua.globals().set("once", once)
    }

    #[cfg(unix)]
    #[test]
    fn threads_are_lent_only_where_the_program_says_so_and_then_to_its_workers_too() {
        let lent = |lua: &Lua| !lua.named_registry_value::<Value>(neoc_abi::THREADS).unwrap().is_nil();
        for (config, lends) in
            [(PackageConfig::default(), false), (PackageConfig::default().lending_threads(), true)]
        {
            let lua = make_engine(crate::Life::new(), &config).unwrap();
            assert_eq!(lent(&lua), lends);
            let worker = crate::engine::worker_engine(&lua).unwrap()(crate::Life::new()).unwrap();
            assert_eq!(lent(&worker), lends, "a worker is as its parent");
        }
        assert!(!lent(&make_bare_engine().unwrap()));
    }

    /// The result of `script` run with [`once_by_hand`].
    fn once_driven_by_hand(script: &str) -> String {
        let lua = Lua::new();
        once_by_hand(&lua).expect("once");
        lua.load(script).eval().expect("script")
    }

    /// A thread that waited for a module that has settled since, and has not run again yet, waits for nothing: the
    /// thread that loaded that module may wait for the first thread's own module without a loop being reported.
    #[test]
    fn a_settled_module_is_not_a_loop() {
        let said = once_driven_by_hand(
            r"
            local said = {}
            local t1 = coroutine.create(function()
                said.a = once('A', nil, 'A', function() coroutine.yield('A pauses') return 'a' end)
                local ok, b = pcall(once, 'B', nil, 'B', function() return 'not this' end)
                said.b = if ok then b else 'error: ' .. b
            end)
            local t2 = coroutine.create(function()
                return once('B', nil, 'B', function()
                    once('A', nil, 'A', function() return 'not this' end)
                    return 'b'
                end)
            end)
            coroutine.resume(t1) -- loads A, which pauses
            coroutine.resume(t2) -- loads B, which waits for A
            coroutine.resume(t1) -- A settles; t1 asks for B, which t2 loads
            coroutine.resume(t2) -- A is there: B settles
            coroutine.resume(t1)
            return `{said.a} | {said.b}`
            ",
        );
        assert_eq!(said, "a | b");
    }

    /// A thread whose wait for a module raised (and that caught it) waits for nothing: the thread loading that module
    /// may wait for the first thread's own module without a loop being reported.
    #[test]
    fn a_wait_that_raised_is_not_a_loop() {
        let said = once_driven_by_hand(
            r"
            local said = {}
            local t1 = coroutine.create(function()
                said.a = once('A', nil, 'A', function()
                    coroutine.yield('A pauses')
                    local ok, b = pcall(once, 'B', nil, 'B', function() return 'not this' end)
                    said.b = if ok then b else 'error: ' .. b
                    return 'a'
                end)
            end)
            local t2 = coroutine.create(function()
                return once('B', nil, 'B', function()
                    raise_next = true
                    said.wait = select(2, pcall(once, 'A', nil, 'A', function() return 'not this' end))
                    coroutine.yield('B pauses')
                    return 'b'
                end)
            end)
            coroutine.resume(t1) -- loads A, which pauses
            coroutine.resume(t2) -- loads B, whose wait for A raises; B pauses
            coroutine.resume(t1) -- A asks for B, which t2 loads
            coroutine.resume(t2) -- B settles
            coroutine.resume(t1)
            return `{said.wait} | {said.b} | {said.a}`
            ",
        );
        assert_eq!(said, "the wait failed | b | a");
    }

    /// A thread that waited for a module that raised a table is told that module's frames, even when the thread that
    /// loaded it caught the failure and loaded another module that raised the same table before the waiter ran again.
    #[test]
    fn a_waiter_gets_the_frames_of_the_load_it_waited_for() -> mlua::Result<()> {
        let lua = Lua::new();
        once_by_hand(&lua)?;
        let globals = lua.globals();
        globals.set("shared", lua.create_table()?)?;
        let a =
            lua.load("coroutine.yield('a pauses')\nerror(shared)").set_name("@./a.luau").into_function()?;
        let b = lua.load("\n\nerror(shared)").set_name("@./b.luau").into_function()?;
        globals.set("a", a)?;
        globals.set("b", b)?;
        let loader: mlua::Thread = lua
            .load("coroutine.create(function() pcall(once, 'A', nil, 'A', a) pcall(once, 'B', nil, 'B', b) end)")
            .eval()?;
        let waiter: mlua::Thread =
            lua.load("coroutine.create(function() once('A', nil, 'A', a) end)").eval()?;
        assert_eq!(loader.resume::<String>(())?, "a pauses");
        assert_eq!(waiter.resume::<String>(())?, "waiting");
        // A raises; the loader catches it and loads B, which raises the same table, before the waiter runs again
        loader.resume::<()>(())?;
        let Err(error) = waiter.resume::<()>(()) else { panic!("the waiter did not fail") };
        let error = crate::report::thread_failed(&lua, &waiter, error);
        let report = crate::report::lute_report(&error);
        assert!(report.contains("./a.luau:2") && !report.contains("./b.luau"), "{report}");
        Ok(())
    }

    /// A module found by name that passes on a table a module it required by path raised keeps that module's frames,
    /// for the thread that loaded it and for one that waited for it.
    #[test]
    fn a_module_found_by_name_passes_on_the_frames_it_came_with() -> mlua::Result<()> {
        let lua = Lua::new();
        once_by_hand(&lua)?;
        let globals = lua.globals();
        let config = lua.load("local settings = {}\nerror({})").set_name("@./config.luau").into_function()?;
        globals.set("config", config)?;
        let outer = lua
            .load("coroutine.yield('outer pauses')\nreturn once('path:config', nil, 'config', config)")
            .set_name("@./outer.luau")
            .into_function()?;
        globals.set("outer", outer)?;
        let (loader, waiter): (mlua::Thread, mlua::Thread) = lua
            .load(
                "local function ask() once('name:outer', 'outer', 'outer', outer) end\n\
                 return coroutine.create(ask), coroutine.create(ask)",
            )
            .eval()?;
        assert_eq!(loader.resume::<String>(())?, "outer pauses");
        assert_eq!(waiter.resume::<String>(())?, "waiting");
        for thread in [&loader, &waiter] {
            let Err(error) = thread.resume::<()>(()) else { panic!("the thread did not fail") };
            let error = crate::report::thread_failed(&lua, thread, error);
            let report = crate::report::lute_report(&error);
            assert!(report.contains("\n[C] function error\n./config.luau:2\n\nstacktrace:"), "{report}");
        }
        Ok(())
    }

    /// Only the engine's own raise counts: a thread that caught a module's table and then raised from a chunk it named
    /// as the engine's `require`, with a function named `fail`, gets no module frames.
    #[test]
    fn a_raise_that_only_looks_like_the_engines_names_no_module() -> mlua::Result<()> {
        let lua = Lua::new();
        once_by_hand(&lua)?;
        let globals = lua.globals();
        let config = lua.load("error({})").set_name("@./config.luau").into_function()?;
        globals.set("config", config)?;
        let forged: Function = lua
            .load("local function fail() error('unrelated', 0) end\nreturn fail")
            .set_name(crate::luau_require::REQUIRE_CHUNK)
            .call(())?;
        globals.set("forged", forged)?;
        let thread: mlua::Thread = lua
            .load(
                "coroutine.create(function() pcall(once, 'path:config', nil, 'config', config) forged() end)",
            )
            .eval()?;
        let Err(error) = thread.resume::<()>(()) else { panic!("the thread did not fail") };
        let reported = crate::report::thread_failed(&lua, &thread, error.clone());
        assert_eq!(crate::report::lute_report(&reported), crate::report::lute_report(&error));
        Ok(())
    }

    /// A thread made to fail through `once` (the global) loading `./config.luau`, which raises a table: its report.
    fn config_failure(lua: &Lua) -> mlua::Result<String> {
        let config = lua.load("local settings = {}\nerror({})").set_name("@./config.luau").into_function()?;
        lua.globals().set("config", config)?;
        let thread: mlua::Thread =
            lua.load("coroutine.create(function() once('path:config', nil, 'config', config) end)").eval()?;
        let error = thread.resume::<()>(()).err().ok_or_else(|| mlua::Error::runtime("it did not fail"))?;
        let error = crate::report::thread_failed(lua, &thread, error);
        Ok(crate::report::lute_report(&error))
    }

    /// The report reads a thread's frames with the `debug.info` there was when `require` was made, never one a script
    /// put in its place; with none there then (an embedder that left `debug` out), it adds no frames.
    #[test]
    fn the_report_never_calls_a_scripts_debug_info() -> mlua::Result<()> {
        let lua = Lua::new();
        once_by_hand(&lua)?;
        lua.load("debug.info = function() called = true error('the script was called') end").exec()?;
        let report = config_failure(&lua)?;
        assert!(report.contains("[C] function error\n./config.luau:2\n"), "{report}");
        assert_eq!(lua.globals().get::<Option<bool>>("called")?, None, "the script's debug.info was called");
        // a `debug` of any other shape: `require` still installs, and its failures name no module
        for debug in ["nil", "false", "{ info = 1 }", "{ info = print }"] {
            let bare = Lua::new();
            bare.load(format!("debug = {debug}")).exec()?;
            once_by_hand(&bare)?;
            let report = config_failure(&bare)?;
            assert!(!report.contains("config.luau"), "{debug}: {report}");
        }
        Ok(())
    }

    /// A `require` made before `require` was installed again still raises through the engine's one raising function, so
    /// its failure still names the module.
    #[test]
    fn a_require_made_before_a_reinstall_still_names_its_module() -> mlua::Result<()> {
        let lua = Lua::new();
        once_by_hand(&lua)?;
        let first: Function = lua.globals().get("once")?;
        once_by_hand(&lua)?;
        lua.globals().set("once", first)?;
        let report = config_failure(&lua)?;
        assert!(report.contains("[C] function error\n./config.luau:2\n"), "{report}");
        Ok(())
    }

    /// An engine whose scripts are compiled with no debug information still names the module whose table its main
    /// thread did not catch.
    #[test]
    fn the_engines_raise_is_known_without_debug_names() -> mlua::Result<()> {
        let lua = Lua::new();
        lua.set_compiler(mlua::chunk::Compiler::new().set_debug_level(0));
        once_by_hand(&lua)?;
        let globals = lua.globals();
        let config = lua.load("error({})").set_name("@./config.luau").into_function()?;
        globals.set("config", config)?;
        let thread: mlua::Thread =
            lua.load("coroutine.create(function() once('path:config', nil, 'config', config) end)").eval()?;
        let Err(error) = thread.resume::<()>(()) else { panic!("the thread did not fail") };
        let error = crate::report::thread_failed(&lua, &thread, error);
        let report = crate::report::lute_report(&error);
        assert!(report.contains("./config.luau"), "{report}");
        Ok(())
    }

    /// A failed load whose table refers to the thread that loaded it does not keep that thread, or its record, alive:
    /// threads that fail loads and are dropped leave nothing behind once collected.
    #[test]
    fn a_failed_load_does_not_keep_its_thread_alive() -> mlua::Result<()> {
        let lua = Lua::new();
        once_by_hand(&lua)?;
        lua.load(
            r"
            for i = 1, 20 do
                coroutine.resume(coroutine.create(function()
                    pcall(once, 'K' .. i, nil, 'K', function() error({ co = coroutine.running() }) end)
                end))
            end
            ",
        )
        .exec()?;
        lua.gc_collect()?;
        lua.gc_collect()?;
        assert_eq!(crate::report::kept(&lua)?.pairs::<Value, Value>().count(), 0);
        Ok(())
    }

    fn files(files: &[(&str, &str)]) -> Arc<dyn ModuleSource> {
        Arc::new(MemorySource::new(
            files.iter().map(|(path, text)| ((*path).to_owned(), text.as_bytes().to_vec())),
        ))
    }

    fn engine(config: &PackageConfig) -> Lua {
        make_engine(crate::Life::new(), config).expect("engine")
    }

    fn config(source: &[(&str, &str)]) -> PackageConfig {
        PackageConfig { lua_path: Some(";;".to_owned()), ..PackageConfig::default() }.reading(files(source))
    }

    fn run(config: &PackageConfig, main: &str) -> mlua::Result<String> {
        engine(config).load(main).set_name("main.luau").eval::<String>()
    }

    /// A module required by path may wait at its top level, as in Lute (`require` hands the path over with a Luau
    /// call), and still resolves its own requires from its file.
    #[tokio::test]
    async fn a_module_required_by_path_may_wait_at_its_top_level() {
        // writable, so the global the test sets reaches the module
        let lua = make_writable_engine(
            crate::Life::new(),
            &config(&[
                ("lib/m.luau", "local n = pause(20) return require('./n') .. n"),
                ("lib/n.luau", "return 'n'"),
            ]),
        )
        .expect("engine");
        let pause =
            crate::lifecycle::async_function(&lua, crate::lifecycle::Role::Timer, |_, n: i64| async move {
                tokio::task::yield_now().await;
                Ok(n + 1)
            });
        lua.globals().set("pause", pause.expect("pause")).expect("global");
        let (value, again, refused): (String, String, String) = lua
            .load("local _, e = pcall(require, './none') return require('./lib/m'), require('./lib/m'), tostring(e)")
            .set_name("@main.luau")
            .eval_async()
            .await
            .expect("script");
        assert_eq!((value.as_str(), again.as_str()), ("n21", "n21"));
        assert!(refused.contains("none"), "{refused}");
    }

    /// A module found by name may wait at its top level too, and two threads that require the same module while its
    /// top level waits share that one run and its result, by path and by name.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn concurrent_requires_share_one_run_and_a_named_module_may_wait() {
        let lua = make_writable_engine(
            crate::Life::new(),
            &PackageConfig {
                lua_path: Some("./?.luau".to_owned()),
                ..config(&[
                    ("m.luau", "runs = runs + 1 pause(20) return { 'by path' }"),
                    ("named.luau", "runs = runs + 1 pause(20) return { 'by name' }"),
                ])
            },
        )
        .expect("engine");
        let pause =
            crate::lifecycle::async_function(&lua, crate::lifecycle::Role::Timer, |_, n: u64| async move {
                tokio::time::sleep(std::time::Duration::from_millis(n)).await;
                Ok(())
            });
        lua.globals().set("pause", pause.expect("pause")).expect("global");
        let (same, runs, value): (bool, i64, String) = lua
            .load(
                r"
                runs = 0
                local first, firstNamed
                coroutine.wrap(function() first = require('./m') end)()
                coroutine.wrap(function() firstNamed = require('named') end)()
                local second, secondNamed = require('./m'), require('named')
                pause(50)
                return first == second and firstNamed == secondNamed, runs, second[1] .. ', ' .. secondNamed[1]
                ",
            )
            .set_name("@main.luau")
            .eval_async()
            .await
            .expect("script");
        assert!(same, "the threads got different modules");
        assert_eq!((runs, value.as_str()), (2, "by path, by name"));
    }

    /// An engine whose `package.path` finds the given files by name, with a global `pause(ms)` that waits.
    fn waiting_engine(files: &[(&str, &str)]) -> Lua {
        let lua = make_writable_engine(
            crate::Life::new(),
            &PackageConfig { lua_path: Some("./?.luau".to_owned()), ..config(files) },
        )
        .expect("engine");
        let pause =
            crate::lifecycle::async_function(&lua, crate::lifecycle::Role::Timer, |_, n: u64| async move {
                tokio::time::sleep(std::time::Duration::from_millis(n)).await;
                Ok(())
            });
        lua.globals().set("pause", pause.expect("pause")).expect("global");
        lua
    }

    /// A thread closed while the module it loads waits at its top level gives the module up: a thread waiting for it
    /// goes on with an error, and the next `require` loads it again, by path and by name.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn closing_the_thread_that_loads_a_module_wakes_its_waiters_and_lets_it_load_again() {
        let lua = waiting_engine(&[
            ("m.luau", "runs = runs + 1 pause(20) return { 'loaded' }"),
            ("named.luau", "runs = runs + 1 pause(20) return { 'loaded' }"),
        ]);
        let (said, runs): (String, i64) = lua
            .load(
                r"
                runs = 0
                local said = {}
                for _, name in { './m', 'named' } do
                    local first = coroutine.create(function() return require(name) end)
                    coroutine.resume(first)
                    local got
                    coroutine.wrap(function()
                        local ok, err = pcall(require, name)
                        got = if ok then 'shared a run that never ended' else err
                    end)()
                    coroutine.close(first)
                    pause(10)
                    table.insert(said, tostring(got))
                    table.insert(said, require(name)[1])
                end
                return table.concat(said, ' | '), runs
                ",
            )
            .set_name("@main.luau")
            .eval_async()
            .await
            .expect("script");
        assert_eq!(
            said,
            "module './m.luau' was not loaded: the thread loading it was closed or cancelled | loaded | \
             module 'named' was not loaded: the thread loading it was closed or cancelled | loaded"
        );
        assert_eq!(runs, 4);
    }

    /// Two threads that each load a module and then, while the other waits at its top level, require the other's are
    /// a loop: each fails with the loop error, and neither waits for ever.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_require_loop_across_threads_fails_instead_of_waiting_for_ever() {
        let lua = waiting_engine(&[
            ("a.luau", "pause(10) require('./b') return {}"),
            ("b.luau", "pause(10) require('./a') return {}"),
            ("na.luau", "pause(10) require('nb') return {}"),
            ("nb.luau", "pause(10) require('na') return {}"),
        ]);
        let said: String = lua
            .load(
                r"
                local said = {}
                for _, pair in { { './a', './b' }, { 'na', 'nb' } } do
                    for _, name in pair do
                        coroutine.wrap(function()
                            local ok, err = pcall(require, name)
                            said[name] = if ok then 'loaded' else err
                        end)()
                    end
                end
                pause(100)
                return `{said['./a']} | {said['./b']} | {said.na} | {said.nb}`
                ",
            )
            .set_name("@main.luau")
            .eval_async()
            .await
            .expect("script");
        // a module found by path that raised has its own frames after the message, as Lute's `require` adds them
        assert_eq!(
            said,
            "loop or previous error loading module './a.luau'[C] function require\n./b.luau:1\n[C] function require\n\
             ./a.luau:1\n | loop or previous error loading module './a.luau'[C] function require\n./b.luau:1\n | \
             loop or previous error loading module 'na' | loop or previous error loading module 'na'"
        );
    }

    /// A thread that requires a module another thread is loading joins that load before any searcher is asked, so it
    /// gets the module even from a searcher that hands its loader out once.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_require_joins_the_load_in_flight_before_searching() {
        let lua = waiting_engine(&[]);
        let (same, value): (bool, String) = lua
            .load(
                r"
                local served = false
                table.insert(package.loaders, 1, function(name)
                    if name ~= 'once' then
                        return nil
                    end
                    if served then
                        return '\n\tno longer served'
                    end
                    served = true
                    return function()
                        pause(20)
                        return { 'once' }
                    end
                end)
                local first
                coroutine.wrap(function() first = require('once') end)()
                local second = require('once')
                return first == second, second[1]
                ",
            )
            .set_name("@main.luau")
            .eval_async()
            .await
            .expect("script");
        assert!(same, "the threads got different modules");
        assert_eq!(value, "once");
    }

    #[test]
    fn package_has_what_the_manual_lists_but_no_bare_name_lookup_of_a_library() {
        let out = run(
            &config(&[]).loading_native(Arc::new(Fake(Vec::new()))),
            r#"
            local names = {}
            for _, key in ipairs({ "loaded", "preload", "loaders", "path", "loadlib", "seeall" }) do
                if package[key] == nil then table.insert(names, key) end
            end
            return table.concat(names, ",") .. "|" .. #package.loaders .. "|" .. type(package.loaded.string)
                .. "|" .. tostring(package.cpath)
            "#,
        );
        assert_eq!(out.unwrap(), "|2|table|nil");
    }

    #[test]
    fn the_initial_path_comes_from_lua_path_with_the_default_where_there_is_a_double_semicolon() {
        let config =
            PackageConfig { lua_path: Some("vendor/?.luau;;".to_owned()), ..PackageConfig::default() };
        let out = run(&config, "return package.path").unwrap();
        assert_eq!(out, format!("vendor/?.luau;{DEFAULT_PATH};"));
    }

    #[test]
    fn preload_comes_first_then_files_and_a_module_is_loaded_once() {
        let config = config(&[("m.luau", "COUNT = (COUNT or 0) + 1\nreturn 'file'")]);
        let out = run(&config, "return require('m') .. require('m') .. COUNT").unwrap();
        assert_eq!(out, "filefile1");
        let out = run(
            &config,
            "package.preload.m = function(name) return 'preloaded ' .. name end return require('m')",
        )
        .unwrap();
        assert_eq!(out, "preloaded m");
        // what a loader returns is stored in package.loaded, and a module that returns nothing is `true`
        let out = run(
            &config,
            "package.preload.n = function() end local a = require('n') return tostring(a) .. tostring(package.loaded.n)",
        );
        assert_eq!(out.unwrap(), "truetrue");
        let out = run(
            &config,
            "package.preload.k = function(name) package.loaded[name] = 'self' end return require('k')",
        );
        assert_eq!(out.unwrap(), "self");
    }

    #[test]
    fn dots_are_folders_and_init_files_are_found() {
        let config = config(&[
            ("a/b.luau", "return 'ab'"),
            ("pkg/init.luau", "return 'init:' .. ..."),
            ("c.lua", "return 'lua'"),
        ]);
        assert_eq!(run(&config, "return require('a.b')").unwrap(), "ab");
        assert_eq!(run(&config, "return require('pkg')").unwrap(), "init:pkg");
        assert_eq!(run(&config, "return require('c')").unwrap(), "lua");
    }

    #[test]
    fn a_module_can_require_its_neighbours_whichever_folder_the_script_is_in() {
        let config =
            config(&[("util.luau", "return 'util'"), ("sub/x.luau", "return require('util') .. 'x'")]);
        assert_eq!(run(&config, "return require('sub.x')").unwrap(), "utilx");
    }

    #[test]
    fn package_path_can_be_assigned_and_the_loaders_use_the_current_value() {
        let config = config(&[("vendor/m.luau", "return 'vendored'")]);
        assert!(run(&config, "return require('m')").is_err());
        assert_eq!(
            run(&config, "package.path = 'vendor/?.luau;' .. package.path return require('m')").unwrap(),
            "vendored"
        );
    }

    #[test]
    fn a_missing_module_lists_what_every_loader_tried() {
        let config = config(&[]).loading_native(Arc::new(Fake(Vec::new())));
        let error = run(&config, "return require('zzz.y')").unwrap_err().to_string();
        // no library is looked for by a bare name: the last line says how to reach one through an alias or a path
        let wanted = [
            "module 'zzz.y' not found:",
            "\n\tno field package.preload['zzz.y']",
            "\n\tno file './zzz/y.luau'",
            "\n\tno file './zzz/y/init.lua'",
            "\n\tif 'zzz.y' is a native library, it is not found by its bare name",
        ];
        assert!(!error.contains(".so'") && !error.contains(".dylib'"), "{error}");
        let at = |part: &str| error.find(part).unwrap_or_else(|| panic!("{part:?} is not in {error}"));
        assert!(wanted.windows(2).all(|pair| at(pair[0]) < at(pair[1])), "{error}");
    }

    #[test]
    fn a_search_that_found_nothing_is_a_not_found_with_every_loaders_word_in_order() {
        struct Advises;
        impl RequirePolicy for Advises {
            fn permit(&self, _: &str, _: &CallSite) -> Result<(), String> {
                Ok(())
            }

            fn not_found(&self, _: &str) -> Option<String> {
                Some("build it first".to_owned())
            }
        }
        let config = config(&[]).policed(Arc::new(Advises)).loading_native(Arc::new(Fake(Vec::new())));
        // a loader of the script's own, first, says a `no field` line of its own with no leading line break
        let script = "table.insert(package.loaders, 1, function(name) return \"no field 'basee64' in the registry\" end) \
                      return require('basee64')";
        let error = run(&config, script).unwrap_err();
        let Some(not_found) = error.downcast_ref::<NotFound>() else {
            panic!("not a NotFound: {error:?}");
        };
        assert_eq!(not_found.name, "basee64");
        assert_eq!(not_found.hint, Hint { meant: None, available: Some("@neoc/<name>".to_owned()) });
        // the script's loader, the Luau files, how to reach a library through an alias, the policy's advice
        let tried = &not_found.tried;
        assert_eq!(
            tried[..5],
            [
                "no field 'basee64' in the registry",
                "no file './basee64.luau'",
                "no file './basee64.lua'",
                "no file './basee64/init.luau'",
                "no file './basee64/init.lua'"
            ]
        );
        assert_eq!(tried.len(), 7, "{tried:?}");
        assert!(tried[5].starts_with("if 'basee64' is a native library"), "{tried:?}");
        assert_eq!(tried.last().map(String::as_str), Some("build it first"));
        // and it reads as it did: what each loader said, as it said it, the preload loader's line included
        let text = not_found.to_string();
        assert!(
            text.starts_with(
                "runtime error: module 'basee64' not found:no field 'basee64' in the registry\n\tno field \
                 package.preload['basee64'] available: @neoc/<name>\n\tno file './basee64.luau'\n\tno file \
                 './basee64.lua'\n\tno file './basee64/init.luau'\n\tno file './basee64/init.lua'\n\tif 'basee64' \
                 is a native library"
            ) && text.ends_with("\n\tbuild it first"),
            "{text}"
        );
        // a former name says its new one, as the preload loader's hint
        let error = run(&config, "return require('lib:neoctest')").unwrap_err();
        let hint = error.downcast_ref::<NotFound>().map(|not_found| not_found.hint.clone());
        assert_eq!(
            hint,
            Some(Hint { meant: Some("lib:neoctest is now @neoc/neoctest".to_owned()), available: None })
        );
    }

    /// What an embedder keeps in the engine's app data and holds while it runs a script.
    struct Held;

    #[test]
    fn a_require_writes_no_app_data_so_an_embedder_may_hold_its_own() {
        let lua = engine(&config(&[("local_mod.luau", "return 'from the file'")]));
        lua.set_app_data(Held);
        let held = lua.app_data_ref::<Held>();
        // a preload miss, then the file: nothing on the way borrows the app data mutably
        let found = lua.load("return require('local_mod')").eval::<String>();
        drop(held);
        assert_eq!(found.ok().as_deref(), Some("from the file"));
    }

    #[test]
    fn a_preload_answer_that_is_a_string_carries_the_hint_of_that_read_alone() {
        let config = config(&[]);
        // a string in `package.preload` says why the module is not there; a former name still says its new one
        let error =
            run(&config, "package.preload['lib:neoctest'] = 'kept elsewhere' return require('lib:neoctest')")
                .unwrap_err();
        let Some(not_found) = error.downcast_ref::<NotFound>() else {
            panic!("not a NotFound: {error:?}");
        };
        assert_eq!(not_found.hint.meant.as_deref(), Some("lib:neoctest is now @neoc/neoctest"));
        assert_eq!(not_found.tried.first().map(String::as_str), Some("kept elsewhere"));
        // the hint of an earlier answer, to a direct call when `acme:json` was there, is not this one's; and a string
        // saying why a module is not there is no module there: only an entry that can be called is available
        let script = "package.preload['acme:json'] = function() end \
                      local earlier = package.loaders[1]('acme:jsn') \
                      package.preload['acme:json'] = nil \
                      package.preload['acme:jsn'] = 'offline' \
                      package.preload['acme:other'] = function() end \
                      package.preload['acme:callable'] = setmetatable({}, { __call = function() end }) \
                      package.preload['acme:plain'] = {} \
                      return require('acme:jsn')";
        let error = run(&config, script).unwrap_err();
        let hint = error.downcast_ref::<NotFound>().map(|not_found| not_found.hint.clone());
        assert_eq!(hint, Some(Hint { meant: None, available: Some("acme:other".to_owned()) }));
    }

    #[test]
    fn the_preload_loader_reads_the_package_it_was_made_with() {
        let lua = engine(&config(&[]));
        lua.load("package.preload['pre'] = function() return 'from preload' end").exec().unwrap();
        let stock: Table = lua.globals().get("package").unwrap();
        // an embedder's own `package`, with no `preload`, that reuses the stock loaders
        let replacement = lua.create_table().unwrap();
        replacement.set("loaders", stock.get::<Table>("loaders").unwrap()).unwrap();
        let found = find_loader(&lua, &replacement, "pre").and_then(|loader| loader.call::<String>("pre"));
        assert_eq!(found.ok().as_deref(), Some("from preload"));
    }

    #[test]
    fn the_preload_loader_answers_from_its_own_package_when_a_searcher_installs_another() {
        let config = config(&[]);
        let lua = engine(&config);
        lua.load("package.preload['pre'] = function() return 'from the first' end").exec().unwrap();
        let first: Table = lua.globals().get("package").unwrap();
        // an embedder's searcher, ahead of the others, that installs a new `package` and finds nothing
        let again = config.clone();
        let reinstall = lua
            .create_function(move |lua, _: String| {
                install(lua, &again)?;
                Ok(Value::Nil)
            })
            .unwrap();
        first.get::<Table>("loaders").unwrap().raw_insert(1, reinstall).unwrap();
        let found = find_loader(&lua, &first, "pre").and_then(|loader| loader.call::<String>("pre"));
        assert_eq!(found.ok().as_deref(), Some("from the first"));
    }

    #[test]
    fn a_require_in_flight_gets_the_original_preload_when_a_searcher_installs_another_package() {
        let config = config(&[]);
        let lua = engine(&config);
        let again = config.clone();
        let reinstall = lua
            .create_function(move |lua, ()| {
                install(lua, &again)?;
                Ok(())
            })
            .unwrap();
        lua.globals().set("reinstall", reinstall).unwrap();
        // the script's searcher, first, installs a new `package` (and a new `require`) and finds nothing; the `require`
        // already asking goes on with the loaders and the preload it began with
        let script = "package.preload['pre'] = function() return 'from the first' end \
                      table.insert(package.loaders, 1, function(name) reinstall() end) \
                      return require('pre')";
        let found = lua.load(script).set_name("main.luau").eval::<String>();
        assert_eq!(found.ok().as_deref(), Some("from the first"));
    }

    #[test]
    fn a_preload_miss_reads_package_preload_once() {
        // `package.preload` that a stateful `__index` gives, a table on the first read only; a later loader has the module
        let script = "local preload = package.preload \
                      rawset(package, 'preload', nil) \
                      local reads = 0 \
                      setmetatable(package, { __index = function(_, key) \
                        if key == 'preload' then reads += 1 if reads == 1 then return preload end end \
                      end }) \
                      table.insert(package.loaders, function(name) \
                        if name == 'late' then return function() return 'found' end end \
                      end) \
                      return require('late') .. ' ' .. reads";
        assert_eq!(run(&config(&[]), script).ok().as_deref(), Some("found 1"));
    }

    #[test]
    fn a_loader_that_raises_is_its_own_failure_not_a_search_that_found_nothing() {
        let config = config(&[]);
        let script = "table.insert(package.loaders, 1, function(name) \
                      error(\"module '\" .. name .. \"' not found: registry unavailable\", 0) end) \
                      return require('plugin_thing')";
        let error = run(&config, script).unwrap_err();
        assert!(error.downcast_ref::<NotFound>().is_none(), "{error:?}");
        assert!(
            error.to_string().contains("module 'plugin_thing' not found: registry unavailable"),
            "{error}"
        );
    }

    #[test]
    fn a_loader_can_say_why_not_or_be_added() {
        let config = config(&[]);
        let out = run(
            &config,
            "table.insert(package.loaders, 2, function(name) if name == 'virtual' then return function() return 'v' end end \
             return '\\n\\tno virtual ' .. name end) return require('virtual')",
        );
        assert_eq!(out.unwrap(), "v");
        let error = run(
            &config,
            "table.insert(package.loaders, 2, function(name) return '\\n\\tnope' end) return require('q')",
        );
        assert!(error.unwrap_err().to_string().contains("\n\tnope"));
    }

    #[test]
    fn a_failing_module_names_its_file_and_a_cycle_is_named() {
        let config = config(&[
            ("boom.luau", "local x = 1\nerror('boom')"),
            ("a.luau", "return require('b')"),
            ("b.luau", "return require('a')"),
        ]);
        assert!(
            run(&config, "return require('boom')").unwrap_err().to_string().contains("boom.luau:2: boom")
        );
        let cycle = run(&config, "return require('a')").unwrap_err().to_string();
        assert!(cycle.contains("loop or previous error loading module 'a'"), "{cycle}");
        // the failure is not remembered
        assert_eq!(
            run(&config, "pcall(require, 'boom') return tostring(pcall(require, 'boom'))").unwrap(),
            "false"
        );
    }

    #[test]
    fn a_name_is_a_module_name_and_a_path_goes_to_luaus_require_by_string() {
        let files = config(&[("a/x.luau", "return 1")]);
        let error = run(&files, "return require('a/x')").unwrap_err().to_string();
        assert!(error.contains("is a path, not a module name"), "{error}");
        assert_eq!(run(&files, "return require('./a/x')").unwrap(), "1");
        assert!(
            !run(&config(&[]), "return require('lib:nothing')").unwrap_err().to_string().contains("no file")
        );
    }

    #[test]
    fn seeall_exposes_the_globals() {
        let out = run(
            &config(&[]),
            "local m = {} package.seeall(m) \
             return tostring(m.string == string and getmetatable(m).__index == _G and _G == package.loaded._G)",
        )
        .unwrap();
        assert_eq!(out, "true");
    }

    /// A loader of "libraries" that are files in a map, each exporting the functions it is told to.
    struct Fake(Vec<(&'static str, &'static [&'static str])>);

    impl NativeLoader for Fake {
        fn exists(&self, path: &str) -> bool {
            self.0.iter().any(|(file, _)| *file == path)
        }

        fn open(&self, lua: &Lua, path: &str, symbol: &str) -> mlua::Result<Option<Function>> {
            let exports =
                self.0.iter().find(|(file, _)| *file == path).map_or(&[][..], |(_, exports)| *exports);
            if !exports.contains(&symbol) {
                return Ok(None);
            }
            let label = format!("{path}:{symbol}");
            lua.create_function(move |_, name: String| Ok(format!("{label}({name})"))).map(Some)
        }

        fn link(&self, _: &str) -> mlua::Result<()> {
            Ok(())
        }
    }

    /// An engine that loads `libraries` ([`Fake`]), with no files of its own.
    fn native(libraries: Vec<(&'static str, &'static [&'static str])>) -> PackageConfig {
        config(&[]).loading_native(Arc::new(Fake(libraries)))
    }

    /// A bare name never reaches a library, wherever one of that name is: not by `LUA_CPATH`, not by a `package.cpath`
    /// the script assigns (there is no C or all-in-one loader). The error says
    /// how to reach it through an alias or a path instead. A name that cannot be a file's, or a path, gets no such
    /// advice, and neither does an engine that loads no library at all.
    #[test]
    fn a_bare_name_never_finds_a_library_and_says_how_to_alias_it() {
        let config = with_libraries(
            &[("main.luau", "")],
            vec![
                ("fast.so", &["luaopen_fast"]),
                ("./fast.so", &["luaopen_fast"]),
                ("lib/fast.so", &["luaopen_fast"]),
            ],
        );
        let error =
            run(&config, "package.cpath = './?.so;lib/?.so' return require('fast')").unwrap_err().to_string();
        assert!(!error.contains("luaopen"), "{error}");
        assert!(
            error.contains(
                r#"if 'fast' is a native library, it is not found by its bare name: add { "aliases": { "fast": "./path/to/libfast" } } to the .luaurc of your project and require("@fast"), or require it by its relative path (require("./path/to/libfast"))"#
            ),
            "{error}"
        );
        assert_eq!(alias_advice("@neoc/fs"), None);
        assert_eq!(alias_advice("a:b"), None);
        assert_eq!(alias_advice("./x"), None);
        let error = run(&self::config(&[]), "return require('fast')").unwrap_err().to_string();
        assert!(!error.contains("native library"), "{error}");
    }

    /// Nothing a script does brings the bare-name lookup back: `package.cpath` is not there to assign, assigning it
    /// is only a field of a table, and a dotted name finds no library of its root (the all-in-one loader is gone).
    #[test]
    fn a_script_cannot_bring_the_bare_name_lookup_back() {
        let config = native(vec![("lib/fast.so", &["luaopen_fast"]), ("lib/a.so", &["luaopen_a_b"])]);
        assert_eq!(
            run(&config, "return tostring(package.cpath) .. '|' .. #package.loaders").unwrap(),
            "nil|2"
        );
        for script in [
            "package.cpath = 'lib/?.so' return require('fast')",
            "package.cpath = 'lib/?.so;;' return require('a.b')",
        ] {
            let error = run(&config, script).unwrap_err().to_string();
            assert!(!error.contains("luaopen") && error.contains("is not found by its bare name"), "{error}");
        }
    }

    /// The library file `lib/<stem>` as this platform names it.
    fn library_file(stem: &str) -> &'static str {
        Box::leak(format!("lib/{stem}.{}", crate::resolve::NATIVE_EXTENSION).into_boxed_str())
    }

    /// Files in memory that, like the file system, are where libraries are found by path.
    struct FileSystemLike(Arc<dyn ModuleSource>);

    impl ModuleSource for FileSystemLike {
        fn read(&self, path: &str) -> Option<Vec<u8>> {
            self.0.read(path)
        }

        fn exists(&self, path: &str) -> bool {
            self.0.exists(path)
        }

        fn is_dir(&self, path: &str) -> bool {
            self.0.is_dir(path)
        }

        fn library_file(&self, path: &str) -> Option<String> {
            Some(path.to_owned())
        }
    }

    /// A configuration whose files are `source`, found like the file system's, and whose libraries are `libraries`
    /// (see [`Fake`]).
    fn with_libraries(
        source: &[(&str, &str)],
        libraries: Vec<(&'static str, &'static [&'static str])>,
    ) -> PackageConfig {
        config(source)
            .reading(Arc::new(FileSystemLike(files(source))))
            .loading_native(Arc::new(Fake(libraries)))
    }

    /// A package run installs the file system's native loader, but its files are an archive's: a library of the same
    /// name beside the archive is never probed, so it neither makes the name ambiguous nor loads.
    #[test]
    fn a_library_outside_an_archive_is_never_probed_by_a_path_inside_it() {
        let outside = library_file("codec");
        let config = config(&[("lib/codec.luau", "return 'luau'")])
            .loading_native(Arc::new(Fake(vec![(outside, &["luaopen_codec"])])));
        assert_eq!(run(&config, "return require('./lib/codec')").unwrap(), "luau");
        let error = run(&config, "return require('./lib/other')").unwrap_err().to_string();
        assert!(!error.contains("luaopen"), "{error}");
        // and a library with no file of the archive's name is not found at all
        let config = super::tests::config(&[("lib/x.luau", "")])
            .loading_native(Arc::new(Fake(vec![(outside, &["luaopen_codec"])])));
        assert!(run(&config, "return require('./lib/codec')").is_err());
    }

    #[test]
    fn a_library_is_required_by_path_and_by_alias_and_is_called_by_its_name() {
        let fast = library_file("fast");
        let config = with_libraries(
            &[
                (".luaurc", r#"{ "aliases": { "libs": "./lib", "mine": "./lib/fast" } }"#),
                ("lib/other.luau", ""),
            ],
            vec![(fast, &["luaopen_fast"])],
        );
        let expected = format!("{fast}:luaopen_fast(fast)");
        assert_eq!(run(&config, "return require('./lib/fast')").unwrap(), expected);
        assert_eq!(run(&config, "return require('@libs/fast')").unwrap(), expected);
        assert_eq!(run(&config, "return require('@mine')").unwrap(), expected);
        // one file is one module, whichever way it was reached
        assert_eq!(
            run(&config, "return tostring(require('@mine') == require('./lib/fast'))").unwrap(),
            "true"
        );
    }

    #[test]
    fn a_library_through_a_path_is_asked_about_by_its_own_name_never_the_alias() {
        struct Records(Arc<Mutex<Vec<String>>>);
        impl RequirePolicy for Records {
            fn permit(&self, _: &str, _: &CallSite) -> Result<(), String> {
                Ok(())
            }

            fn permit_native(&self, module: &str, file: &str, _: &CallSite) -> Result<(), String> {
                self.0.lock().unwrap().push(format!("{module} ({file})"));
                Err("refused".to_owned())
            }
        }
        let asked = Arc::new(Mutex::new(Vec::new()));
        let libmy = library_file("libmy_lib");
        let config = with_libraries(
            &[(".luaurc", r#"{ "aliases": { "other": "./lib/libmy_lib" } }"#), ("lib/x.luau", "")],
            vec![(libmy, &["luaopen_my_lib"])],
        )
        .policed(Arc::new(Records(asked.clone())));
        let error = run(&config, "return require('@other')").unwrap_err().to_string();
        assert!(error.contains("permission denied for module \"my_lib\""), "{error}");
        assert_eq!(asked.lock().unwrap().as_slice(), [format!("my_lib ({libmy})")]);
    }

    #[test]
    fn a_library_through_a_path_follows_the_hyphen_rule_and_may_have_no_entry() {
        let (hyphen, bare) = (library_file("v2-my"), library_file("bare"));
        let config = with_libraries(&[("lib/x.luau", "")], vec![(hyphen, &["luaopen_my"]), (bare, &[])]);
        assert_eq!(
            run(&config, "return require('./lib/v2-my')").unwrap(),
            format!("{hyphen}:luaopen_my(v2-my)")
        );
        let error = run(&config, "return require('./lib/bare')").unwrap_err().to_string();
        assert!(error.contains("no module 'bare' in file"), "{error}");
    }

    #[test]
    fn a_library_the_loader_refuses_is_refused_through_a_path_with_its_reason() {
        struct Refuses;
        impl NativeLoader for Refuses {
            fn exists(&self, path: &str) -> bool {
                path == library_file("old")
            }

            fn open(&self, _: &Lua, path: &str, _: &str) -> mlua::Result<Option<Function>> {
                Err(mlua::Error::external(format!("native module x ({path}) was built for another neoc")))
            }

            fn link(&self, _: &str) -> mlua::Result<()> {
                Ok(())
            }
        }
        let config = config(&[("lib/x.luau", "")])
            .reading(Arc::new(FileSystemLike(files(&[("lib/x.luau", "")]))))
            .loading_native(Arc::new(Refuses));
        let error = run(&config, "return require('./lib/old')").unwrap_err().to_string();
        assert!(error.contains("was built for another neoc"), "{error}");
    }

    #[test]
    fn a_name_a_luau_file_and_a_library_both_answer_is_ambiguous() {
        let fast = library_file("fast");
        let config = with_libraries(&[("lib/fast.luau", "return 1")], vec![(fast, &["luaopen_fast"])]);
        let error = run(&config, "return require('./lib/fast')").unwrap_err().to_string();
        assert!(error.contains("ambiguous"), "{error}");
    }

    #[test]
    fn no_library_is_found_without_a_loader_or_without_a_library_extension() {
        // the engine has no native loader: the library is not looked for
        let error =
            run(&config(&[("lib/x.luau", "")]), "return require('./lib/fast')").unwrap_err().to_string();
        assert!(error.contains("fast"), "{error}");
        // the loader knows a file, but it has no library extension
        let config = with_libraries(&[("lib/x.luau", "")], vec![("lib/odd.luau", &["luaopen_odd"])]);
        let error = run(&config, "return require('./lib/odd')").unwrap_err().to_string();
        assert!(error.contains("odd"), "{error}");
    }

    #[test]
    fn loadlib_returns_the_function_or_nil_and_why() {
        let config = native(vec![("lib/fast.so", &["luaopen_fast"])]);
        let out = run(
            &config,
            "local f = package.loadlib('lib/fast.so', 'luaopen_fast') local n, why, where = package.loadlib('lib/fast.so', 'other') \
             return f('x') .. tostring(n) .. why .. where .. tostring(package.loadlib('lib/fast.so', '*'))",
        );
        assert_eq!(out.unwrap(), "lib/fast.so:luaopen_fast(x)nilundefined symbol: otherinittrue");
        let (nil, _, stage) = engine(&PackageConfig::default())
            .load("return package.loadlib('x.so', 'f')")
            .eval::<(Value, String, String)>()
            .unwrap();
        assert!(nil.is_nil() && stage == "absent");
    }

    #[test]
    fn a_policy_is_asked_before_a_native_library_loads() {
        struct Never;
        impl RequirePolicy for Never {
            fn permit(&self, _: &str, _: &CallSite) -> Result<(), String> {
                Ok(())
            }

            fn permit_native(&self, module: &str, file: &str, _: &CallSite) -> Result<(), String> {
                Err(format!("{module} ({file}) is refused"))
            }
        }
        let fast = library_file("fast");
        let config =
            with_libraries(&[("lib/x.luau", "")], vec![(fast, &["luaopen_fast"])]).policed(Arc::new(Never));
        let error = run(&config, "return require('./lib/fast')").unwrap_err().to_string();
        assert!(error.contains(&format!("fast ({fast}) is refused")), "{error}");
        let config = native(vec![("lib/fast.so", &["luaopen_fast"])]).policed(Arc::new(Never));
        let error =
            run(&config, "return package.loadlib('lib/fast.so', 'luaopen_fast')").unwrap_err().to_string();
        assert!(error.contains("fast (lib/fast.so) is refused"), "{error}");
    }

    #[test]
    fn loadlib_is_asked_about_under_the_name_require_uses() {
        for (file, module) in [
            ("lib/libmy_lib.dylib", "my_lib"),
            ("my_lib.so", "my_lib"),
            ("libmy_lib.so", "my_lib"),
            ("lib.so", "lib"),
            ("a/libx.y.so", "x"),
        ] {
            assert_eq!(module_of_file(file), module, "{file}");
        }
    }

    #[test]
    fn a_policy_may_add_advice_to_a_module_not_found() {
        struct Advises;
        impl RequirePolicy for Advises {
            fn permit(&self, _: &str, _: &CallSite) -> Result<(), String> {
                Ok(())
            }

            fn not_found(&self, module: &str) -> Option<String> {
                (module == "built_later").then(|| "build it first".to_owned())
            }
        }
        let config = config(&[]).policed(Arc::new(Advises));
        assert!(
            run(&config, "return require('built_later')")
                .unwrap_err()
                .to_string()
                .contains("\n\tbuild it first")
        );
        assert!(!run(&config, "return require('other')").unwrap_err().to_string().contains("build it first"));
    }

    /// As Lute runs each module on a thread of its own (`luaL_sandboxthread`): a module required by path sets globals
    /// of its own, which the script does not see, and reads the built-ins, not the script's globals.
    #[test]
    fn a_module_required_by_path_has_globals_of_its_own() {
        let config = config(&[
            ("leaks.luau", "leaked = 'from module'\nreturn leaked"),
            ("reads.luau", "return type(print) .. ',' .. tostring(mine)"),
        ]);
        assert_eq!(run(&config, "require('./leaks') return tostring(leaked)").unwrap(), "nil");
        assert_eq!(
            run(&config, "mine = 1 print = 'shadowed' return require('./reads')").unwrap(),
            "function,nil"
        );
        // its own global is still its own, and the built-ins stay read-only to it
        assert_eq!(run(&config, "return require('./leaks')").unwrap(), "from module");
        let config = super::tests::config(&[("writes.luau", "string.extra = 1 return 1")]);
        assert!(run(&config, "return require('./writes')").unwrap_err().to_string().contains("readonly"));
    }

    /// A module's functions keep the module's globals wherever they run: called from the script, inside a coroutine.
    #[test]
    fn a_modules_functions_keep_its_globals() {
        let config = config(&[(
            "m.luau",
            "secret = 42\nreturn { get = function() return coroutine.wrap(function() return secret end)() end }",
        )]);
        assert_eq!(run(&config, "secret = 1 return tostring(require('./m').get())").unwrap(), "42");
    }

    /// Lute's `@std` libraries see the original built-ins, whatever the script shadows.
    #[test]
    fn lutes_std_sees_the_original_print() {
        let out = run(
            &config(&[]),
            r#"
            local seen = 0
            print = function() seen += 1 end
            require("@std/test/reporter").simple({ failures = {}, total = 0, passed = 0, failed = 0 })
            return tostring(seen)
            "#,
        );
        assert_eq!(out.unwrap(), "0", "the reporter printed through the built-in print, not the script's");
    }

    /// A module the Lua 5.1 loaders find by name shares the script's globals, as Lua 5.1's modules do.
    #[test]
    fn a_module_found_by_name_shares_the_scripts_globals() {
        let config = config(&[("named.luau", "from_named = 1\nreturn tostring(from_main)")]);
        assert_eq!(
            run(&config, "from_main = 2 return require('named') .. tostring(from_named)").unwrap(),
            "21"
        );
    }

    /// Two files on one global table: what one of them sets later, the other reads, though Luau would settle a global's
    /// field (`state.count`) once, as it loads a file on a table marked safe.
    #[test]
    fn a_module_found_by_name_reads_a_shared_global_as_it_is_now() {
        let config = config(&[("reader.luau", "return function() return state.count .. seen end")]);
        let script = "state = { count = 1 } seen = 'a' local read = require('reader') local first = read()
            state = { count = 2 } seen = 'b' return first .. read()";
        assert_eq!(run(&config, script).unwrap(), "1a2b");
        let config = super::tests::config(&[("sets.luau", "state = { count = 2 } return true")]);
        let script = "state = { count = 1 } local function read() return state.count end
            local first = read() require('sets') return first .. ',' .. read()";
        assert_eq!(run(&config, script).unwrap(), "1,2");
    }

    /// A built-in the script puts its own in the place of is its own, in the same file and in one that shares its globals;
    /// `package.path` reads as it was last set.
    #[test]
    fn a_shadowed_built_in_and_a_set_path_read_as_they_are_now() {
        let config = config(&[("by_name.luau", "local n = ... return math.abs(#n)")]);
        let script = "local before = math.abs(-1) math = { abs = function() return 'mine' end }
            return before .. math.abs(-1) .. require('by_name')";
        assert_eq!(run(&config, script).unwrap(), "1minemine");
        assert_eq!(run(&config, "package.path = 'x/?.luau' return package.path").unwrap(), "x/?.luau");
    }

    /// A worker's built-ins are read-only exactly when its parent's are.
    #[test]
    fn a_worker_follows_its_parents_read_only_choice() {
        let worker_of =
            |parent: &Lua| crate::worker_engine(parent).expect("worker engine")(crate::Life::new());
        let frozen = worker_of(&engine(&config(&[]))).expect("worker");
        assert!(frozen.load("string.extra = 1").exec().unwrap_err().to_string().contains("readonly"));

        let writable = make_bare_engine().expect("engine");
        install_runtime_state(&writable, crate::Life::new()).expect("runtime state");
        install(&writable, &config(&[])).expect("install");
        let worker = worker_of(&writable).expect("worker");
        let extra: i64 =
            worker.load("string.extra = 1 return string.extra").eval().expect("a writable worker");
        assert_eq!(extra, 1);
        writable.load("string.extra = 2").exec().expect("the parent stays writable too");
    }

    #[test]
    fn a_worker_engine_resolves_files_as_its_parent_does() {
        let config = config(&[("m.luau", "return 'm'")]);
        let parent = engine(&config);
        let worker =
            crate::worker_engine(&parent).expect("worker engine")(crate::Life::new()).expect("worker");
        assert_eq!(worker.load("return require('m')").eval::<String>().unwrap(), "m");
    }
}
