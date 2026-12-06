//! The registry of Lute's native modules: `@lute/process`, `@lute/system` and the others Lute builds in C++, written
//! here in Rust, one crate each (`neoc-vm-lute-<module>`, in `crates/neoc-vm-lute-native/<module>`).
//!
//! A module appears here by existing, as the built-in modules do in [`modules`](crate::modules): its crate submits a
//! [`LuteModule`] (`neoc_vm_core::inventory::submit!`), and a program that links the crate offers it. Luau's
//! require-by-string reaches it at `@lute/<name>` ([`luau_require`](crate::luau_require)), and the engine's
//! [`RequirePolicy`](crate::modules::RequirePolicy) is asked about it under that name, `@lute/process`, as about any
//! built-in module: Lute's pure-Luau `@std` and `@batteries` need no grant, since they can only use what was granted.
//!
//! A native module's functions raise their errors as Lute's do, as plain Lua strings: build each with [`function`],
//! which raises a [`LuteError`] as a string (after the caller's position for a [`LuteError::Located`] one, as
//! `luaL_error` adds it) where an `mlua::Error` would reach the script as an error object. A function that waits (a
//! file, a child process, a stream: where Lute yields to its scheduler) is built with [`async_function`]: its thread
//! waits in the [scheduler](crate::scheduler) and the others run meanwhile.

use std::future::Future;

use mlua::{FromLuaMulti, Function, IntoLuaMulti, Lua, MaybeSend, MultiValue, Table, Value};

use crate::lifecycle::{Role, async_function as host_async_function};

/// One of Lute's native modules: its name below `@lute` (`process`, `net/client`) and what builds its table.
pub struct LuteModule {
    /// The module's path below `@lute`, `/`-separated, without an extension: `process` is `@lute/process`.
    pub name: &'static str,
    /// Builds the module's table in `lua`, as Lute's `luteopen_<module>` pushes it.
    pub open: fn(&Lua) -> mlua::Result<Table>,
}

inventory::collect!(LuteModule);

/// What an engine is running, as it was given on the command line: Lute's `process.args[1]`.
struct Program(String);

/// Records what `lua` is running, as the person gave it (`s.luau` of `neoc run s.luau`), for `@lute/process.args`,
/// which starts with it as Lute's does (`lute run s.luau a b` gives `{"s.luau", "a", "b"}`). A host sets it before the
/// script runs; an engine without one gives the arguments alone.
pub fn set_program(lua: &Lua, program: &str) {
    lua.set_app_data(Program(program.to_owned()));
}

/// What [`set_program`] recorded for `lua`, if anything.
#[must_use]
pub fn program(lua: &Lua) -> Option<String> {
    lua.app_data_ref::<Program>().map(|program| program.0.clone())
}

/// What a native Lute function raises, as Lute's C++ raises it.
#[derive(Debug)]
pub enum LuteError {
    /// A failure Lute reports through its scheduler (`UVRequest::fail`, then `scheduleLuauError`, which pushes the
    /// message with `lua_pushlstring` and resumes the thread with it as the error): the message alone.
    Plain(String),
    /// `luaL_error` (and the argument checks built on it, `luaL_checkstring`): the message after the position of the
    /// Luau code that called the function (`main.luau:3: `), or alone when the caller is not Luau code (`pcall(f)`).
    Located(String),
    /// An error of the engine itself (out of memory, the script ending with `process.exit`), raised as it is.
    Engine(mlua::Error),
}

impl From<mlua::Error> for LuteError {
    fn from(error: mlua::Error) -> Self {
        Self::Engine(error)
    }
}

/// What a native Lute function returns: its values, or the error it raises as Lute does.
pub type LuteResult<T> = Result<T, LuteError>;

/// The Luau that raises what a native function reports: given the Rust function, a function that calls it and, when
/// it reports a message, raises it with `error(message, 0)`, a plain string.
const RAISE: &str = r"
local error = error
local function finish(ok, ...)
    if ok then
        return ...
    end
    error((...), 0)
end
return function(native)
    return function(...)
        return finish(native(...))
    end
end
";

/// The function of [`RAISE`] in an engine, compiled once.
struct Raise(Function);

/// How far up the stack the code that called a native function is, seen from the Rust function: the Rust function
/// itself (0), the [`RAISE`] wrapper that called it (1), then the caller (2). Luau makes no tail calls, so the wrapper
/// is always there.
const CALLER: usize = 2;

/// A function of a native Lute module: `body` run on the call's arguments, the [`LuteError`] it returns raised as a
/// plain string as Lute raises it, so a `pcall` around it catches a `string` with Lute's exact message.
///
/// # Errors
/// Fails when the engine cannot allocate the function.
pub fn function<A, R, F>(lua: &Lua, body: F) -> mlua::Result<Function>
where
    A: FromLuaMulti,
    R: IntoLuaMulti,
    F: Fn(&Lua, A) -> LuteResult<R> + MaybeSend + 'static,
{
    let native = lua.create_function(move |lua, args: A| -> mlua::Result<MultiValue> {
        let message = match body(lua, args) {
            Ok(values) => {
                let mut values = values.into_lua_multi(lua)?;
                values.push_front(Value::Boolean(true));
                return Ok(values);
            }
            Err(LuteError::Engine(error)) => return Err(error),
            Err(LuteError::Plain(message)) => message,
            Err(LuteError::Located(message)) => position(lua, CALLER) + &message,
        };
        Ok(MultiValue::from_iter([Value::Boolean(false), Value::String(lua.create_string(message)?)]))
    })?;
    raise(lua)?.call(native)
}

/// How far up the stack the code that called an [`async_function`] is, seen from the Rust function while it starts
/// its work: the Rust function (0), mlua's Luau wrapper that polls the future (1), the [`RAISE`] wrapper (2), the
/// caller (3).
const ASYNC_CALLER: usize = 3;

/// A function of a native Lute module that waits, as Lute's yield to its scheduler: `body` checks the call's arguments
/// and starts the work (a [`LuteError::Located`] it returns has the caller's position, as from [`function`]); the
/// calling thread waits for the future it returns, and other threads run meanwhile. Called in a coroutine the script
/// resumed itself (`coroutine.resume`), it yields that coroutine (with no values) to its resumer, and the scheduler
/// resumes it when the work is done, as Lute's loop does ([`wait_yielding`](crate::scheduler::wait_yielding)). What
/// the future fails with is
/// raised as a plain string (a [`LuteError::Located`] one too: the position is no longer known), as Lute's
/// `UVRequest::fail` raises it.
///
/// # Errors
/// Fails when the engine cannot allocate the function.
pub fn async_function<A, R, F, Fut>(lua: &Lua, body: F) -> mlua::Result<Function>
where
    A: FromLuaMulti,
    R: IntoLuaMulti + 'static,
    F: Fn(&Lua, A) -> LuteResult<Fut> + Send + 'static,
    Fut: Future<Output = LuteResult<R>> + Send + 'static,
{
    let native = host_async_function(lua, Role::Wait, move |lua: Lua, args: A| {
        let started = match body(&lua, args) {
            Err(LuteError::Located(message)) => {
                Err(LuteError::Plain(position(&lua, ASYNC_CALLER) + &message))
            }
            other => other,
        };
        // a coroutine the script resumed itself inside a scheduler thread yields to its resumer while it waits, as
        // in Lute, and the scheduler resumes it
        let nested = crate::scheduler::nested(&lua);
        async move {
            let message = match started {
                Ok(work) => {
                    match if nested { crate::scheduler::wait_yielding(&lua, work).await? } else { work.await }
                    {
                        Ok(values) => {
                            let mut values = values.into_lua_multi(&lua)?;
                            values.push_front(Value::Boolean(true));
                            return Ok(values);
                        }
                        Err(LuteError::Engine(error)) => return Err(error),
                        Err(LuteError::Plain(message) | LuteError::Located(message)) => message,
                    }
                }
                Err(LuteError::Engine(error)) => return Err(error),
                Err(LuteError::Plain(message) | LuteError::Located(message)) => message,
            };
            Ok(MultiValue::from_iter([Value::Boolean(false), Value::String(lua.create_string(message)?)]))
        }
    })?;
    raise(lua)?.call(native)
}

/// `luaL_where(L, level)`: `<short_src>:<line>: ` of the function `level` up the stack when it is Luau code running a
/// line, and otherwise nothing.
fn position(lua: &Lua, level: usize) -> String {
    lua.inspect_stack(level, |debug| {
        let line = debug.current_line().filter(|line| *line > 0)?;
        let source = debug.source();
        Some(format!("{}:{line}: ", source.short_src.as_deref().unwrap_or("?")))
    })
    .flatten()
    .unwrap_or_default()
}

fn raise(lua: &Lua) -> mlua::Result<Function> {
    if let Some(raise) = lua.app_data_ref::<Raise>() {
        return Ok(raise.0.clone());
    }
    let raise: Function = lua.load(RAISE).set_name("=lute").eval()?;
    lua.set_app_data(Raise(raise.clone()));
    Ok(raise)
}

/// The alias Lute's native modules answer to: `require("@lute/process")`.
pub const ALIAS: &str = "lute";

/// The native module `name` (below `@lute`), when the program links it.
#[must_use]
pub fn module(name: &str) -> Option<&'static LuteModule> {
    inventory::iter::<LuteModule>.into_iter().find(|module| module.name == name)
}

/// The names of the native modules the program links, sorted.
#[must_use]
pub fn names() -> Vec<&'static str> {
    let mut names: Vec<&str> = inventory::iter::<LuteModule>.into_iter().map(|module| module.name).collect();
    names.sort_unstable();
    names
}

/// The name a policy is asked about for the native module `name`: `@lute/process`.
#[must_use]
pub fn grant_name(name: &str) -> String {
    format!("@{ALIAS}/{name}")
}

/// Whether `path` (below `@lute`, empty for the root) is a folder of native modules: a prefix of one's name.
#[must_use]
pub fn is_dir(path: &str) -> bool {
    is_dir_of(path, |_| true)
}

/// Whether `path` (below `@lute`, empty for the root) is a folder of the native modules `include` keeps: a prefix of
/// one's name. The root is always a folder.
#[must_use]
pub fn is_dir_of(path: &str, include: impl Fn(&str) -> bool) -> bool {
    path.is_empty() || {
        let prefix = format!("{path}/");
        inventory::iter::<LuteModule>
            .into_iter()
            .any(|module| module.name.starts_with(&prefix) && include(module.name))
    }
}

/// The native module a virtual file below `@lute` stands for, as Lute's file system of modules has them
/// (`lute/require/src/lutevfs.cpp`): `process.luau` is `process`, and `net/init.luau` is `net` when `net` is also a
/// folder (`net/client`). Only `.luau` files exist there.
#[must_use]
pub fn file(path: &str) -> Option<&'static LuteModule> {
    let module = path.strip_suffix(".luau")?;
    let (name, is_init) = module.strip_suffix("/init").map_or((module, false), |folder| (folder, true));
    let found = self::module(name)?;
    (is_init == is_dir(name)).then_some(found)
}

#[cfg(test)]
mod tests {
    use super::{LuteError, LuteResult, function};

    /// A Lua with four native functions: one failing plainly, one failing as `luaL_error` does, one that works and one
    /// whose failure is the engine's.
    fn lua() -> mlua::Lua {
        let lua = mlua::Lua::new();
        let plain = function(&lua, |_, ()| -> LuteResult<()> {
            Err(LuteError::Plain("Error opening file x: no such file or directory".to_owned()))
        });
        let located = function(&lua, |_, ()| -> LuteResult<()> {
            Err(LuteError::Located("Error: no file supplied\n".to_owned()))
        });
        let fine = function(&lua, |_, (a, b): (i64, i64)| -> LuteResult<(i64, i64)> { Ok((a + b, a * b)) });
        let engine = function(&lua, |_, ()| -> LuteResult<()> { Err(mlua::Error::runtime("engine").into()) });
        for (name, made) in [("plain", plain), ("located", located), ("fine", fine), ("engine", engine)] {
            lua.globals().set(name, made.expect("a function")).expect("a global");
        }
        lua
    }

    /// A plain failure reaches `pcall` as the string Lute raises, with nothing added.
    #[test]
    fn a_plain_failure_is_caught_as_the_string_alone() {
        let (kind, message): (String, String) = lua()
            .load("local ok, e = pcall(plain) assert(not ok) return typeof(e), e")
            .set_name("@main.luau")
            .eval()
            .expect("script");
        assert_eq!(kind, "string");
        assert_eq!(message, "Error opening file x: no such file or directory");
    }

    /// `luaL_error` puts the calling line first, and nothing when the caller is not Luau code.
    #[test]
    fn a_located_failure_has_the_callers_position() {
        let (kind, message, direct): (String, String, String) = lua()
            .load("local ok, e = pcall(function()\n  located()\nend)\nlocal _, d = pcall(located)\nreturn typeof(e), e, d")
            .set_name("@main.luau")
            .eval()
            .expect("script");
        assert_eq!(kind, "string");
        assert_eq!(message, "main.luau:2: Error: no file supplied\n");
        assert_eq!(direct, "Error: no file supplied\n");
    }

    /// An async function waits in its future, and raises as a sync one does: an argument refused before it waits after
    /// the calling line, what the work refused as the message alone.
    #[tokio::test]
    async fn an_async_function_waits_and_raises_as_lute_does() {
        let lua = mlua::Lua::new();
        let double = super::async_function(&lua, |_, n: i64| -> LuteResult<_> {
            if n < 0 {
                return Err(LuteError::Located("negative".to_owned()));
            }
            Ok(async move {
                tokio::task::yield_now().await;
                if n == 0 { Err(LuteError::Plain("zero".to_owned())) } else { Ok(n * 2) }
            })
        });
        lua.globals().set("double", double.expect("a function")).expect("a global");
        let (value, negative, zero): (i64, String, String) = lua
            .load(
                "local _, negative = pcall(function()\n  double(-1)\nend)\nlocal _, zero = pcall(double, 0)\n\
                 return double(21), negative, zero",
            )
            .set_name("@main.luau")
            .eval_async()
            .await
            .expect("script");
        assert_eq!((value, negative.as_str(), zero.as_str()), (42, "main.luau:2: negative", "zero"));
    }

    /// The registry's lookups, over the module the `luau_require` tests link at `@lute/neoc-test/answer`.
    #[test]
    fn the_registry_finds_folders_files_and_names() {
        use super::{file, grant_name, is_dir, is_dir_of, module, names};
        assert!(module("neoc-test/answer").is_some() && module("neoc-test").is_none());
        assert!(is_dir("") && is_dir("neoc-test") && !is_dir("neoc-test/answer") && !is_dir("nope"));
        assert!(is_dir_of("neoc-test", |name| name.ends_with("answer")));
        assert!(!is_dir_of("neoc-test", |_| false));
        assert!(file("neoc-test/answer.luau").is_some());
        assert!(file("neoc-test/answer/init.luau").is_none(), "an init file stands for a folder only");
        assert!(file("neoc-test/answer.lua").is_none() && file("nope.luau").is_none());
        assert!(names().contains(&"neoc-test/answer"));
        assert!(names().windows(2).all(|pair| pair[0] <= pair[1]), "sorted");
        assert_eq!(grant_name("process"), "@lute/process");
    }

    #[test]
    fn the_program_is_what_the_host_recorded() {
        let lua = mlua::Lua::new();
        assert_eq!(super::program(&lua), None);
        super::set_program(&lua, "s.luau");
        assert_eq!(super::program(&lua).as_deref(), Some("s.luau"));
    }

    #[test]
    fn values_pass_through_and_engine_errors_stay_the_engines() {
        let lua = lua();
        let (sum, product): (i64, i64) = lua.load("return fine(2, 3)").eval().expect("script");
        assert_eq!((sum, product), (5, 6));
        let kind: String = lua.load("local _, e = pcall(engine) return typeof(e)").eval().expect("script");
        assert_ne!(kind, "string");
    }
}
