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

/// What an engine is running and its arguments, as they were given on the command line: Lute's `process.args`.
struct Invocation(Vec<String>);

/// Records what `lua` is running, as the person gave it (`s.luau` of `neoc run s.luau`), and the script's arguments,
/// for `@lute/process.args`, which holds both as Lute's does (`lute run s.luau a b` gives `{"s.luau", "a", "b"}`). A
/// host sets it before the script runs, so what the script does to its own `_NEOC_ARGS` changes nothing here; an
/// engine without one has no arguments.
pub fn set_invocation(lua: &Lua, program: &str, args: &[String]) {
    let mut invocation = Vec::with_capacity(args.len() + 1);
    invocation.push(program.to_owned());
    invocation.extend_from_slice(args);
    lua.set_app_data(Invocation(invocation));
}

/// What [`set_invocation`] recorded for `lua`, the program first, if anything.
#[must_use]
pub fn invocation(lua: &Lua) -> Option<Vec<String>> {
    lua.app_data_ref::<Invocation>().map(|invocation| invocation.0.clone())
}

/// The chunk name of what calls a script's main chunk with its arguments ([`with_invocation`]): one of the engine's
/// own frames, which a stack trace leaves out.
pub const MAIN_CHUNK: &str = "=__neoc_main";

/// Calls the main chunk with what `...` holds, given as a table with its count.
const MAIN: &str = r"
local main, args, unpack = ...
return function()
    return main(unpack(args, 1, args.n))
end
";

/// `main` called as Lute calls a script's main chunk: `...` is the invocation [`set_invocation`] recorded, what is run as
/// it was given and then its arguments (`lute run s.luau a b` gives `s.luau`, `a`, `b`). `main` itself when nothing was
/// recorded.
///
/// # Errors
/// Fails when the engine cannot allocate the function.
pub fn with_invocation(lua: &Lua, main: Function) -> mlua::Result<Function> {
    let Some(invocation) = invocation(lua) else { return Ok(main) };
    let args = lua.create_sequence_from(invocation.iter().map(String::as_str))?;
    args.raw_set("n", invocation.len())?;
    let unpack: Function = crate::engine::built_ins(lua)?.get::<Table>("table")?.get("unpack")?;
    lua.load(MAIN).set_name(MAIN_CHUNK).call((main, args, unpack))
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

/// What Luau's `typeof` says `value` is (`luaT_objtypename`): a userdata's `__type` (`duration`), `number` for every
/// number, `userdata` for a light userdata.
#[must_use]
pub fn type_of(value: &Value) -> String {
    match value {
        Value::Integer(_) | Value::Number(_) => "number".to_owned(),
        Value::LightUserData(_) => "userdata".to_owned(),
        Value::UserData(data) => {
            data.type_name().map_or_else(|_| "userdata".to_owned(), |name| name.to_string_lossy())
        }
        other => other.type_name().to_owned(),
    }
}

/// `luaL_typeerrorL`, the message of a wrong argument as Luau words it: `invalid argument #<n> to '<function>'
/// (<expected> expected, got <typeof>)`, or `missing argument #<n> to '<function>' (<expected> expected)` when the call
/// gave no argument there (`value` is `None`), raised after the caller's position.
#[must_use]
pub fn type_error(value: Option<&Value>, index: usize, function: &str, expected: &str) -> LuteError {
    LuteError::Located(match value {
        Some(value) => {
            format!("invalid argument #{index} to '{function}' ({expected} expected, got {})", type_of(value))
        }
        None => format!("missing argument #{index} to '{function}' ({expected} expected)"),
    })
}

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
/// calling thread waits for the future it returns, and other threads run meanwhile. What the future fails with is
/// raised as a plain string (a [`LuteError::Located`] one too: the position is no longer known), as Lute's
/// `UVRequest::fail` raises it.
///
/// How the calling thread waits:
/// - a thread the host resumes (the main chunk, a scheduler thread, a `std:thread` worker:
///   [`host_resumes`](crate::lifecycle::host_resumes)) waits in the future, and the host resumes it when the work is
///   done;
/// - a coroutine the script resumed itself (`coroutine.resume`, `coroutine.wrap`) yields (with no values) to its
///   resumer, and the scheduler resumes it when the work is done, as Lute's loop does (every async host function
///   waits so, [`lifecycle`](crate::lifecycle));
/// - in an engine with no scheduler, nothing would resume such a coroutine: the call waits in it, holding the VM, and
///   gives the coroutine its result.
///
/// Where the script may not yield (inside a metamethod, a `table.sort` comparator, the top level of a module the Lua
/// 5.1 loaders find by name) a call that has to wait fails as Lute's does ("attempt to yield across
/// metamethod/C-call boundary").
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
    // an engine set up without the record of the threads the host resumes (a bare `Lua`) starts it now, before the
    // script calls the function: the thread running now is recorded at its next resume
    crate::lifecycle::record_host_threads(lua);
    let native = host_async_function(lua, Role::Wait, move |lua: Lua, args: A| {
        let started = match body(&lua, args) {
            Err(LuteError::Located(message)) => {
                Err(LuteError::Plain(position(&lua, ASYNC_CALLER) + &message))
            }
            other => other,
        };
        // nothing would resume a coroutine the script resumed itself in an engine with no scheduler
        let in_the_call =
            crate::lifecycle::host_resumes(&lua) == Some(false) && !crate::scheduler::installed(&lua);
        async move {
            let message = match started {
                Ok(work) => {
                    let done = if in_the_call { block_in_call(work)? } else { work.await };
                    match done {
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

/// Runs `work` to its end in the call, holding the VM (a coroutine the script resumed itself, in an engine with no
/// scheduler): on a multi-threaded runtime without starving its other
/// tasks (`block_in_place`); on a runtime of one thread, by parking the thread until the work wakes it (the work must
/// not need that runtime's timers or sockets: a process's or a file's wait runs on the blocking pool); outside a
/// runtime, on a runtime of its own.
fn block_in_call<F: Future>(work: F) -> mlua::Result<F::Output> {
    use tokio::runtime::{Builder, Handle, RuntimeFlavor};
    match Handle::try_current() {
        Ok(handle) if handle.runtime_flavor() == RuntimeFlavor::MultiThread => {
            Ok(tokio::task::block_in_place(|| handle.block_on(work)))
        }
        Ok(_) => Ok(park_on(work)),
        Err(_) => Ok(Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(mlua::Error::external)?
            .block_on(work)),
    }
}

/// Polls `work` on this thread, parking it until the work wakes it.
fn park_on<F: Future>(work: F) -> F::Output {
    struct Unpark(std::thread::Thread);
    impl std::task::Wake for Unpark {
        fn wake(self: std::sync::Arc<Self>) {
            self.0.unpark();
        }
        fn wake_by_ref(self: &std::sync::Arc<Self>) {
            self.0.unpark();
        }
    }
    let waker = std::task::Waker::from(std::sync::Arc::new(Unpark(std::thread::current())));
    let mut cx = std::task::Context::from_waker(&waker);
    let mut work = std::pin::pin!(work);
    loop {
        if let std::task::Poll::Ready(done) = work.as_mut().poll(&mut cx) {
            return done;
        }
        std::thread::park();
    }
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
    // on the engine's own built-ins: a script that shadowed `error` before its first `require("@lute/...")` changes
    // nothing here
    let raise: Function =
        lua.load(RAISE).set_name("=lute").set_environment(crate::engine::built_ins(lua)?).eval()?;
    // kept for the next module, unless the engine's app data is borrowed now (a module required inside a `std:task`
    // task, while the scheduler holds its own): then it is compiled again next time
    let _ = lua.try_set_app_data(Raise(raise.clone()));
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
    fn the_invocation_is_what_the_host_recorded() {
        let lua = mlua::Lua::new();
        assert_eq!(super::invocation(&lua), None);
        super::set_invocation(&lua, "s.luau", &["a".to_owned()]);
        assert_eq!(super::invocation(&lua), Some(vec!["s.luau".to_owned(), "a".to_owned()]));
    }

    /// The main chunk's `...` is the invocation, what is run first; with nothing recorded the chunk is called as it is.
    #[test]
    fn the_main_chunk_is_given_the_invocation() {
        let lua = mlua::Lua::new();
        let main = lua.load("return select('#', ...), ...").into_function().expect("chunk");
        let bare: (i64,) = super::with_invocation(&lua, main.clone()).and_then(|f| f.call(())).expect("call");
        assert_eq!(bare, (0,));
        super::set_invocation(&lua, "s.luau", &["a".to_owned(), "b c".to_owned()]);
        let given: (i64, String, String, String) =
            super::with_invocation(&lua, main).and_then(|f| f.call(())).expect("call");
        assert_eq!(given, (3, "s.luau".to_owned(), "a".to_owned(), "b c".to_owned()));
    }

    /// `typeof`'s names, and `luaL_typeerrorL`'s two wordings.
    #[test]
    fn a_wrong_argument_is_worded_as_luau_words_it() {
        use mlua::{LightUserData, Value};
        struct Plain;
        impl mlua::UserData for Plain {}
        let lua = mlua::Lua::new();
        let named: Value = lua.load("return newproxy()").eval().expect("proxy");
        let plain = Value::UserData(lua.create_userdata(Plain).expect("userdata"));
        assert_eq!(super::type_of(&Value::Integer(1)), "number");
        assert_eq!(super::type_of(&Value::Number(1.5)), "number");
        assert_eq!(super::type_of(&Value::LightUserData(LightUserData(std::ptr::null_mut()))), "userdata");
        // mlua names a userdata's type after its Rust type, as `typeof` gives it
        assert_eq!(super::type_of(&plain), "Plain");
        assert_eq!(super::type_of(&named), "userdata");
        assert_eq!(super::type_of(&Value::Boolean(true)), "boolean");
        // after the caller's position, as `luaL_error` raises it
        let message =
            |error: LuteError| if let LuteError::Located(message) = error { Some(message) } else { None };
        assert_eq!(
            message(super::type_error(Some(&Value::Nil), 2, "f", "string")),
            Some("invalid argument #2 to 'f' (string expected, got nil)".to_owned())
        );
        assert_eq!(
            message(super::type_error(None, 1, "f", "number")),
            Some("missing argument #1 to 'f' (number expected)".to_owned())
        );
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
