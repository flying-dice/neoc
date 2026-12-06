//! `@lute/process`, as Lute's `lute/process/src/process.cpp` builds it (`luteopen_process`): a read-only table of
//! functions, with `env` (the environment, see [`env`]) and `args` (the script's arguments).
//!
//! Each function behaves as Lute's C++ does where that differs from its `.luau` definitions, and raises its errors as
//! Lute does, as plain strings ([`neoc_vm_core::lute::function`]). The pinned Lute has no `pid` and no `onSignal`, so
//! neither is here. `run` and `system` ([`spawn`]) yield the calling thread while the process runs, as Lute's do.

#![allow(clippy::needless_pass_by_value)] // mlua hands a function its arguments by value

mod env;
mod spawn;
mod uv;

use std::sync::OnceLock;

use neoc_vm_core::lute::{LuteError, LuteResult, function};
use neoc_vm_core::mlua::{self, Function, Lua, Table, Value};

neoc_vm_core::inventory::submit! {
    neoc_vm_core::lute::LuteModule { name: "process", open }
}

/// The module's table, read-only as Lute leaves it.
///
/// # Errors
/// Fails when the engine cannot allocate the table or a function.
pub fn open(lua: &Lua) -> mlua::Result<Table> {
    let process = lua.create_table()?;
    process.raw_set("run", neoc_vm_core::lute::async_function(lua, spawn::run)?)?;
    process.raw_set("system", neoc_vm_core::lute::async_function(lua, spawn::system)?)?;
    process.raw_set("homedir", homedir(lua)?)?;
    process.raw_set("cwd", cwd(lua)?)?;
    process.raw_set("exit", exit(lua)?)?;
    process.raw_set("execPath", exec_path(lua)?)?;
    process.raw_set("env", env::table(lua)?)?;
    process.raw_set("args", args(lua)?)?;
    process.set_readonly(true);
    Ok(process)
}

/// `exit(code?)`: ends the program with `code`. As Lute's `exitFunc`: `code` is read as `luaL_optinteger` reads it
/// (absent or `nil` is 0; a number, or a string Luau reads as one, is truncated toward zero to a C `int`, so `1.5` is
/// 1 and `"3.5"` is 3; anything else is refused), and the program ends as C's `exit` ends it, with what was printed
/// written out. neoc ends it as it ends every run ([`neoc_vm_std::exit`]): the processes the script started are
/// killed first.
fn exit(lua: &Lua) -> mlua::Result<Function> {
    function(lua, |lua, code: Option<Value>| -> LuteResult<()> {
        let code = match code {
            None | Some(Value::Nil) => 0,
            Some(value) => {
                let kind = value.type_name();
                let number = lua.coerce_number(value)?.ok_or_else(|| {
                    LuteError::Located(format!("invalid argument #1 to 'exit' (number expected, got {kind})"))
                })?;
                exit_code(number)
            }
        };
        flush();
        neoc_vm_std::exit(code)
    })
}

/// The C `int` Luau's `lua_tointegerx` makes of a number (`luai_num2int`, a C cast): truncated toward zero. Out of
/// range the cast saturates, as it does on arm64, and NaN is 0.
#[allow(clippy::cast_possible_truncation)]
fn exit_code(number: f64) -> i32 {
    number as i32
}

/// `cwd()`: the program's working folder, as Lute's `cwd` gives it from libuv's `uv_cwd` (`getcwd`): absolute, with
/// no trailing separator but at a root, and as the bytes the system holds.
fn cwd(lua: &Lua) -> mlua::Result<Function> {
    function(lua, |lua, ()| {
        let dir = std::env::current_dir().map_err(|error| {
            LuteError::Located(format!("failed to get current working directory: {error}"))
        })?;
        Ok(lua.create_string(uv::os_bytes(dir.as_os_str()))?)
    })
}

/// `homedir()`: the user's home folder, as libuv's `uv_os_homedir` finds it: `HOME` when it is set (even empty), else
/// the user's entry in the password database (`USERPROFILE`, else the profile folder, on Windows). A `HOME` the script
/// set through `env` counts; one it unset falls back to what the program's own environment says.
fn homedir(lua: &Lua) -> mlua::Result<Function> {
    function(lua, |lua, ()| {
        #[cfg(windows)]
        const HOME: &[u8] = b"USERPROFILE";
        #[cfg(not(windows))]
        const HOME: &[u8] = b"HOME";
        let home = match env::get(HOME) {
            Some(home) => home,
            None => std::env::home_dir().map(|home| uv::os_bytes(home.as_os_str())).ok_or_else(|| {
                LuteError::Located("failed to get home directory: no such file or directory".to_owned())
            })?,
        };
        Ok(lua.create_string(home)?)
    })
}

/// `execPath()`: the path of the running program (neoc), as libuv's `uv_exepath` gives it: resolved through links
/// on macOS (`realpath`) and Linux (`/proc/self/exe`), as the system gives it elsewhere. Read once, as Lute caches it.
fn exec_path(lua: &Lua) -> mlua::Result<Function> {
    static PATH: OnceLock<Result<Vec<u8>, String>> = OnceLock::new();
    function(lua, |lua, ()| {
        let path = PATH.get_or_init(|| {
            let path = std::env::current_exe();
            #[cfg(unix)]
            let path = path.and_then(std::fs::canonicalize);
            path.map(|path| uv::os_bytes(path.as_os_str())).map_err(|error| uv::strerror(&error))
        });
        match path {
            Ok(path) => Ok(lua.create_string(path)?),
            Err(error) => Err(LuteError::Located(format!("Failed to get executable path: {error}"))),
        }
    })
}

/// `args`: what is being run and its arguments, read-only, as Lute gives them from the script's path on (`lute run
/// script.luau a b` is `{"script.luau", "a", "b"}`): the program the host recorded
/// ([`set_program`](neoc_vm_core::lute::set_program)), then the script's arguments (`_NEOC_ARGS`, read when the module
/// is first required).
fn args(lua: &Lua) -> mlua::Result<Table> {
    let args = lua.create_table()?;
    if let Some(program) = neoc_vm_core::lute::program(lua) {
        args.raw_push(program)?;
    }
    if let Value::Table(given) = lua.globals().raw_get::<Value>("_NEOC_ARGS")? {
        for arg in given.sequence_values::<Value>() {
            if let Value::String(arg) = arg? {
                args.raw_push(arg)?;
            }
        }
    }
    args.set_readonly(true);
    Ok(args)
}

/// Writes out what Rust's standard streams hold, as C's `exit` flushes C's: `print` writes through C's `stdout`, which
/// `exit` flushes, and a module's writes through Rust's are flushed here.
fn flush() {
    use std::io::Write as _;
    let _ = std::io::stdout().flush();
    let _ = std::io::stderr().flush();
}

#[cfg(test)]
mod tests {
    use super::{exit_code, open};
    use neoc_vm_core::mlua;

    /// `run` and `system` wait, as Lute's yield: a chunk runs to its end on a runtime of its own.
    trait Blocking {
        fn exec_now(self) -> mlua::Result<()>;
        fn eval_now<T: mlua::FromLuaMulti>(self) -> mlua::Result<T>;
    }

    fn runtime() -> tokio::runtime::Runtime {
        tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap()
    }

    impl Blocking for mlua::chunk::Chunk<'_> {
        fn exec_now(self) -> mlua::Result<()> {
            runtime().block_on(self.exec_async())
        }

        fn eval_now<T: mlua::FromLuaMulti>(self) -> mlua::Result<T> {
            runtime().block_on(self.eval_async())
        }
    }

    /// A Lua with `process` as a global.
    fn lua() -> mlua::Lua {
        let lua = mlua::Lua::new();
        lua.globals().set("process", open(&lua).unwrap()).unwrap();
        lua
    }

    /// What a `pcall` around `code` (one line of `main.luau`) catches: always a string, as Lute raises it.
    fn caught(lua: &mlua::Lua, code: &str) -> String {
        let (kind, message): (String, String) = lua
            .load(format!(
                "local ok, e = pcall(function() {code} end) assert(not ok, 'no error') return typeof(e), e"
            ))
            .set_name("@main.luau")
            .eval_now()
            .unwrap();
        assert_eq!(kind, "string", "{code}");
        message
    }

    #[test]
    fn a_code_is_truncated_toward_zero_as_luau_makes_an_int() {
        assert_eq!(exit_code(1.5), 1);
        assert_eq!(exit_code(-1.9), -1);
        assert_eq!(exit_code(3.0), 3);
        assert_eq!(exit_code(1e12), i32::MAX);
        assert_eq!(exit_code(f64::NAN), 0);
    }

    #[test]
    fn the_engine_offers_it_only_when_its_offered_modules_name_it() {
        let open_with = |allowed: &[&str]| {
            let lua = mlua::Lua::new();
            neoc_vm_core::package::install(&lua, &neoc_vm_core::PackageConfig::default().allowing(allowed))?;
            lua.load("return type(require('@lute/process').exit)").set_name("main.luau").eval::<String>()
        };
        assert!(open_with(&[]).is_err());
        assert!(open_with(&["std:process"]).is_err());
        assert_eq!(open_with(&["@lute/process"]).ok().as_deref(), Some("function"));
    }

    #[test]
    fn the_table_is_read_only_and_holds_what_lute_offers() {
        let lua = mlua::Lua::new();
        let process = open(&lua).unwrap();
        assert!(process.is_readonly());
        for name in ["run", "system", "homedir", "cwd", "exit", "execPath"] {
            assert!(process.get::<mlua::Function>(name).is_ok(), "{name}");
        }
        assert!(process.get::<mlua::Table>("env").is_ok());
        assert!(process.get::<mlua::Table>("args").unwrap().is_readonly());
        for name in ["pid", "onSignal"] {
            assert!(process.get::<mlua::Value>(name).unwrap().is_nil(), "{name}");
        }
    }

    /// The shell the options name runs the command, and with none named `$SHELL`, then `/bin/sh`.
    #[cfg(unix)]
    #[test]
    fn a_command_runs_in_the_named_shell_the_environments_or_the_fallback() {
        let lua = lua();
        let stdout = |code: &str| lua.load(code).eval_now::<String>().unwrap();
        assert_eq!(
            stdout(r#"return process.system("echo named", { system = "/bin/sh" }).stdout"#),
            "named\n"
        );
        // an empty name is no name
        assert_eq!(stdout(r#"return process.system("echo empty", { system = "" }).stdout"#), "empty\n");
        // with no $SHELL at all the fallback runs it; the variable is put back afterwards
        let original: Option<String> = lua.load("return process.env.SHELL").eval_now().unwrap();
        lua.load("process.env.SHELL = nil").exec_now().unwrap();
        assert_eq!(stdout(r#"return process.system("echo fallback").stdout"#), "fallback\n");
        lua.globals().set("original", original).unwrap();
        lua.load("process.env.SHELL = original").exec_now().unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_program_that_cannot_start_and_a_bad_stdio_are_refused() {
        let lua = lua();
        let e = caught(&lua, r#"process.run({ "/neoc/no/such/program" })"#);
        assert_eq!(e, "main.luau:1: Failed to spawn process: no such file or directory");
        let e = caught(&lua, r#"process.run({ "true" }, { stdio = "nope" })"#);
        assert_eq!(e, "main.luau:1: Invalid stdio kind: nope");
        assert_eq!(
            caught(&lua, "process.run({})"),
            "main.luau:1: process.run requires a non-empty table of arguments"
        );
        assert_eq!(
            caught(&lua, r#"process.run({ "" })"#),
            "main.luau:1: process.run requires a non-empty command as the first argument"
        );
        assert_eq!(
            caught(&lua, r#"process.run({ "true" }, { env = 1 })"#),
            "main.luau:1: process option 'env' must be a table"
        );
        let none: String =
            lua.load(r#"return process.run({ "true" }, { stdio = "none" }).stdout"#).eval_now().unwrap();
        assert_eq!(none, "");
    }

    #[test]
    fn cwd_is_the_working_folder() {
        let lua = mlua::Lua::new();
        let process = open(&lua).unwrap();
        let cwd: String = process.get::<mlua::Function>("cwd").unwrap().call(()).unwrap();
        assert_eq!(std::path::PathBuf::from(cwd), std::env::current_dir().unwrap());
    }

    #[test]
    fn home_and_exec_path_are_the_systems() {
        let lua = lua();
        let (home, exe): (String, String) =
            lua.load("return process.homedir(), process.execPath()").eval_now().unwrap();
        assert_eq!(Some(std::path::PathBuf::from(home)), std::env::home_dir());
        assert_eq!(std::path::PathBuf::from(exe), std::env::current_exe().unwrap().canonicalize().unwrap());
    }

    #[test]
    fn args_are_the_scripts_arguments() {
        let lua = mlua::Lua::new();
        lua.load("_NEOC_ARGS = { 'a', 'b' }").exec_now().unwrap();
        lua.globals().set("process", open(&lua).unwrap()).unwrap();
        let (count, first, second): (i64, String, String) =
            lua.load("return #process.args, process.args[1], process.args[2]").eval_now().unwrap();
        assert_eq!((count, first.as_str(), second.as_str()), (2, "a", "b"));
        assert_eq!(caught(&lua, "process.args[3] = 'c'"), "main.luau:1: attempt to modify a readonly table");
        let none: i64 = super::tests::lua().load("return #process.args").eval_now().unwrap();
        assert_eq!(none, 0);
    }

    #[test]
    fn args_start_with_the_program_as_lutes_do() {
        let lua = mlua::Lua::new();
        neoc_vm_core::lute::set_program(&lua, "s.luau");
        lua.load("_NEOC_ARGS = { 'a', 'b' }").exec_now().unwrap();
        lua.globals().set("process", open(&lua).unwrap()).unwrap();
        let joined: String = lua.load("return table.concat(process.args, '|')").eval_now().unwrap();
        assert_eq!(joined, "s.luau|a|b");

        let alone = mlua::Lua::new();
        neoc_vm_core::lute::set_program(&alone, "s.luau");
        alone.globals().set("process", open(&alone).unwrap()).unwrap();
        let joined: String = alone.load("return table.concat(process.args, '|')").eval_now().unwrap();
        assert_eq!(joined, "s.luau");
    }

    /// Refused as Lute's `luaL_optinteger` refuses it: a string after the calling line, which `pcall` catches.
    #[test]
    fn a_code_that_is_not_a_number_is_refused_as_lute_refuses_it() {
        assert_eq!(
            caught(&lua(), "process.exit({})"),
            "main.luau:1: invalid argument #1 to 'exit' (number expected, got table)"
        );
    }

    #[cfg(unix)]
    #[test]
    fn run_gives_how_the_process_ended_and_what_it_wrote() {
        let lua = lua();
        let (ok, code, out, err, signal): (bool, f64, String, String, Option<String>) = lua
            .load(
                "local r = process.run({ 'sh', '-c', 'printf \"a\\r\\nb\"; printf e >&2; exit 3' }) \
                 return r.ok, r.exitcode, r.stdout, r.stderr, r.signal",
            )
            .eval_now()
            .unwrap();
        assert_eq!((ok, code, out.as_str(), err.as_str(), signal), (false, 3.0, "a\nb", "e", None));

        let (ok, code, signal): (bool, f64, String) = lua
            .load("local r = process.run({ 'sh', '-c', 'kill -9 $$' }) return r.ok, r.exitcode, r.signal")
            .eval_now()
            .unwrap();
        assert_eq!((ok, code, signal.as_str()), (false, 0.0, "9"));
    }

    #[cfg(unix)]
    #[test]
    fn run_takes_a_folder_an_environment_and_streams() {
        let lua = lua();
        let (dir, var, none, inherited): (String, String, String, String) = lua
            .load(
                r#"
                local dir = process.run({ "pwd" }, { cwd = "/" }).stdout
                local var = process.run({ "sh", "-c", "printf %s \"$NEOC_LUTE_X\"" }, { env = { NEOC_LUTE_X = "y" } }).stdout
                local none = process.run({ "echo", "hi" }, { stdio = "none" }).stdout
                local inherited = process.run({ "true" }, { stdio = "inherit" }).stdout
                return dir, var, none, inherited
                "#,
            )
            .eval_now()
            .unwrap();
        assert_eq!((dir.as_str(), var.as_str(), none.as_str(), inherited.as_str()), ("/\n", "y", "", ""));
    }

    #[cfg(unix)]
    #[test]
    fn env_is_read_written_and_reaches_the_processes_started() {
        let lua = lua();
        let (set, child, walked, unset): (String, String, bool, bool) = lua
            .load(
                r#"
                process.env.NEOC_LUTE_PROCESS_LIB_TEST = "v"
                local set = process.env.NEOC_LUTE_PROCESS_LIB_TEST
                local child = process.system("printf %s \"$NEOC_LUTE_PROCESS_LIB_TEST\"").stdout
                local walked = false
                for name, value in process.env do
                    if name == "NEOC_LUTE_PROCESS_LIB_TEST" then walked = value == "v" end
                end
                process.env.NEOC_LUTE_PROCESS_LIB_TEST = nil
                return set, child, walked, process.env.NEOC_LUTE_PROCESS_LIB_TEST == nil
                "#,
            )
            .eval_now()
            .unwrap();
        assert_eq!((set.as_str(), child.as_str(), walked, unset), ("v", "v", true, true));
        assert_eq!(
            caught(&lua, "process.env['A=B'] = 'x'"),
            "main.luau:1: Failed to set environment variable: invalid argument"
        );
    }

    /// The messages of Lute's `processRunOptionsErrorCases` and `processSystemOptionsErrorCases`.
    #[test]
    fn bad_arguments_are_refused_as_lute_refuses_them() {
        let lua = lua();
        for (code, message) in [
            ("process.run({})", "process.run requires a non-empty table of arguments"),
            ("process.run({ huh = 42 })", "process.run requires a non-empty table of arguments"),
            ("process.run('echo')", "process.run expects a table of arguments as the first parameter"),
            ("process.run({ '' })", "process.run requires a non-empty command as the first argument"),
            (
                "process.run({ 'echo' }, { cwd = {} })",
                "invalid argument #-1 to 'run' (string expected, got table)",
            ),
            (
                "process.run({ 'echo' }, { stdio = {} })",
                "invalid argument #-1 to 'run' (string expected, got table)",
            ),
            (
                "process.run({ 'echo' }, { system = {} })",
                "invalid argument #-1 to 'run' (string expected, got table)",
            ),
            ("process.run({ 'echo' }, { env = 'x' })", "process option 'env' must be a table"),
            ("process.run({ 'echo' }, 'x')", "process options must be a table"),
            ("process.run({ 'echo' }, { stdio = 'loud' })", "Invalid stdio kind: loud"),
            ("process.system(nil)", "invalid argument #1 to 'system' (string expected, got nil)"),
            ("process.system()", "missing argument #1 to 'system' (string expected)"),
            ("process.system({})", "invalid argument #1 to 'system' (string expected, got table)"),
            ("process.system('')", "process.system requires a non-empty string as the command"),
            (
                "process.system('echo', { system = {} })",
                "invalid argument #-1 to 'system' (string expected, got table)",
            ),
            ("process.run({ 'neoc-no-such-program' })", "Failed to spawn process: no such file or directory"),
        ] {
            assert_eq!(caught(&lua, code), format!("main.luau:1: {message}"), "{code}");
        }
    }

    #[test]
    fn the_module_is_registered_at_lute_process() {
        assert!(neoc_vm_core::lute::module("process").is_some());
    }
}
