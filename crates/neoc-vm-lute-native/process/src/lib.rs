//! `@lute/process`, as Lute's `lute/process/src/process.cpp` builds it (`luteopen_process`): a read-only table of
//! functions, with `env` (the environment, see [`env`]) and `args` (the script's arguments).
//!
//! Each function behaves as Lute's C++ does where that differs from its `.luau` definitions, and raises its errors as
//! Lute does, as plain strings ([`neoc_vm_core::lute::function`]). The pinned Lute has no `pid` and no `onSignal`, so
//! neither is here. `run` and `system` ([`spawn`]) yield the calling thread while the process runs, as Lute's do
//! ([`neoc_vm_core::lute::async_function`]).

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

/// The variable `name` as a script sees it through `process.env`: the program's environment after the changes made
/// there, as Lute's `setenv` would leave it for the other modules (`@lute/net` reads its proxy variables so).
#[must_use]
pub fn env_var(name: &str) -> Option<Vec<u8>> {
    env::get(name.as_bytes())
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
/// set through `env` counts, and one it unset is not there: the password database's entry answers, as it does in Lute
/// after `unsetenv`.
fn homedir(lua: &Lua) -> mlua::Result<Function> {
    function(lua, |lua, ()| {
        #[cfg(windows)]
        const HOME: &[u8] = b"USERPROFILE";
        #[cfg(not(windows))]
        const HOME: &[u8] = b"HOME";
        let home = match env::get(HOME) {
            Some(home) => home,
            None => account_home().ok_or_else(|| {
                LuteError::Located("failed to get home directory: no such file or directory".to_owned())
            })?,
        };
        Ok(lua.create_string(home)?)
    })
}

/// The home folder of the account neoc runs as, as libuv's `uv__getpwuid_r(geteuid())` finds it: never `HOME`.
#[cfg(unix)]
fn account_home() -> Option<Vec<u8>> {
    let user = nix::unistd::User::from_uid(nix::unistd::Uid::effective()).ok()??;
    Some(uv::os_bytes(user.dir.as_os_str()))
}

/// The user's profile folder. The standard library reads the program's own `USERPROFILE` first, so a script that
/// unset it through `env` gets the program's value, where libuv asks the system (`GetUserProfileDirectoryW`).
#[cfg(not(unix))]
fn account_home() -> Option<Vec<u8>> {
    std::env::home_dir().map(|home| uv::os_bytes(home.as_os_str()))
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
/// script.luau a b` is `{"script.luau", "a", "b"}`): the invocation the host recorded before the script ran
/// ([`set_invocation`](neoc_vm_core::lute::set_invocation)), whatever the script has done to `_NEOC_ARGS` since.
fn args(lua: &Lua) -> mlua::Result<Table> {
    let args = lua.create_sequence_from(neoc_vm_core::lute::invocation(lua).unwrap_or_default())?;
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

    /// A Lua with `process` as a global.
    fn lua() -> mlua::Lua {
        let lua = mlua::Lua::new();
        lua.globals().set("process", open(&lua).unwrap()).unwrap();
        lua
    }

    /// Whether the process `pid` still runs: one that ended and that nobody has reaped yet (a zombie) does not.
    #[cfg(unix)]
    fn runs(pid: i32) -> bool {
        let out =
            std::process::Command::new("ps").args(["-o", "stat=", "-p", &pid.to_string()]).output().unwrap();
        let state = String::from_utf8_lossy(&out.stdout);
        let state = state.trim();
        !state.is_empty() && !state.starts_with('Z')
    }

    /// What a `pcall` around `code` (one line of `main.luau`) catches: always a string, as Lute raises it.
    fn caught(lua: &mlua::Lua, code: &str) -> String {
        let (kind, message): (String, String) = lua
            .load(format!(
                "local ok, e = pcall(function() {code} end) assert(not ok, 'no error') return typeof(e), e"
            ))
            .set_name("@main.luau")
            .eval()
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
        assert!(open_with(&["@neoc/process"]).is_err());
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
        let stdout = |code: &str| lua.load(code).eval::<String>().unwrap();
        assert_eq!(
            stdout(r#"return process.system("echo named", { system = "/bin/sh" }).stdout"#),
            "named\n"
        );
        // an empty name is no name
        assert_eq!(stdout(r#"return process.system("echo empty", { system = "" }).stdout"#), "empty\n");
        // with no $SHELL at all the fallback runs it; the variable is put back afterwards
        let original: Option<String> = lua.load("return process.env.SHELL").eval().unwrap();
        lua.load("process.env.SHELL = nil").exec().unwrap();
        assert_eq!(stdout(r#"return process.system("echo fallback").stdout"#), "fallback\n");
        lua.globals().set("original", original).unwrap();
        lua.load("process.env.SHELL = original").exec().unwrap();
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
            lua.load(r#"return process.run({ "true" }, { stdio = "none" }).stdout"#).eval().unwrap();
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
            lua.load("return process.homedir(), process.execPath()").eval().unwrap();
        assert_eq!(Some(std::path::PathBuf::from(home)), std::env::home_dir());
        // both resolved, so that Windows' `\\?\` form of a path is on each side
        let resolved = |path: std::path::PathBuf| path.canonicalize().unwrap();
        assert_eq!(resolved(exe.into()), resolved(std::env::current_exe().unwrap()));

        // with `HOME` unset the account's own home answers, as libuv's `getpwuid_r` does, not the program's `HOME`
        #[cfg(unix)]
        {
            let account = nix::unistd::User::from_uid(nix::unistd::Uid::effective()).unwrap().unwrap().dir;
            let unset: String = lua
                .load("local home = process.env.HOME process.env.HOME = nil local after = process.homedir() process.env.HOME = home return after")
                .eval()
                .unwrap();
            assert_eq!(std::path::PathBuf::from(unset), account);
        }
    }

    #[test]
    fn args_are_the_invocation_recorded_before_the_script_ran() {
        let lua = mlua::Lua::new();
        neoc_vm_core::lute::set_invocation(&lua, "s.luau", &["a".to_owned(), "b".to_owned()]);
        // what the script does to `_NEOC_ARGS` before it requires the module changes nothing
        lua.load("_NEOC_ARGS = { 'a', 'b' } table.remove(_NEOC_ARGS, 1)").exec().unwrap();
        lua.globals().set("process", open(&lua).unwrap()).unwrap();
        let joined: String = lua.load("return table.concat(process.args, '|')").eval().unwrap();
        assert_eq!(joined, "s.luau|a|b");
        assert_eq!(caught(&lua, "process.args[4] = 'c'"), "main.luau:1: attempt to modify a readonly table");

        let alone = mlua::Lua::new();
        neoc_vm_core::lute::set_invocation(&alone, "s.luau", &[]);
        alone.globals().set("process", open(&alone).unwrap()).unwrap();
        let joined: String = alone.load("return table.concat(process.args, '|')").eval().unwrap();
        assert_eq!(joined, "s.luau");

        // an engine no host recorded an invocation for has no arguments, whatever `_NEOC_ARGS` holds
        let bare = mlua::Lua::new();
        bare.load("_NEOC_ARGS = { 'a' }").exec().unwrap();
        bare.globals().set("process", open(&bare).unwrap()).unwrap();
        let none: i64 = bare.load("return #process.args").eval().unwrap();
        assert_eq!(none, 0);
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
            .eval()
            .unwrap();
        assert_eq!((ok, code, out.as_str(), err.as_str(), signal), (false, 3.0, "a\nb", "e", None));

        let (ok, code, signal): (bool, f64, String) = lua
            .load("local r = process.run({ 'sh', '-c', 'kill -9 $$' }) return r.ok, r.exitcode, r.signal")
            .eval()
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
            .eval()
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
            .eval()
            .unwrap();
        assert_eq!((set.as_str(), child.as_str(), walked, unset), ("v", "v", true, true));
        assert_eq!(
            caught(&lua, "process.env['A=B'] = 'x'"),
            "main.luau:1: Failed to set environment variable: invalid argument"
        );
    }

    /// Where the script may yield, as a script neoc runs may, the call waits without holding the thread: on a runtime
    /// of one thread a timer fires while the process runs. Its errors are Lute's, after the caller's position.
    #[cfg(unix)]
    #[tokio::test(flavor = "current_thread")]
    async fn where_the_script_may_yield_run_waits_without_holding_the_thread() {
        let lua = lua();
        let call = lua
            .load(
                r#"
                local r = process.run({ "sh", "-c", "sleep 0.4; printf hi" })
                local ok, e = pcall(function() process.run({}) end)
                return coroutine.isyieldable(), r.stdout, e
                "#,
            )
            .set_name("@main.luau")
            .eval_async::<(bool, String, String)>();
        let start = std::time::Instant::now();
        let timer = async {
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
            start.elapsed()
        };
        let (ran, fired) = tokio::join!(call, timer);
        let (yieldable, out, message) = ran.unwrap();
        assert!(yieldable);
        assert_eq!(out, "hi");
        assert_eq!(message, "main.luau:3: process.run requires a non-empty table of arguments");
        assert!(fired < std::time::Duration::from_millis(300), "the timer waited for the process: {fired:?}");
    }

    /// In a coroutine the script resumes itself (`coroutine.wrap`, `coroutine.resume`) of an engine with no scheduler,
    /// nothing would resume a wait, so the call waits in the call there and gives its result to the coroutine, which
    /// runs on to its end. (With a scheduler the coroutine yields to its resumer as in Lute: `@lute/task`'s tests.)
    #[cfg(unix)]
    #[tokio::test(flavor = "current_thread")]
    async fn in_a_coroutine_the_script_resumes_run_gives_its_result() {
        let lua = lua();
        let (wrapped, resumed, status, after): (String, String, String, String) = lua
            .load(
                r#"
                local wrapped = coroutine.wrap(function()
                    return process.run({ "sh", "-c", "sleep 0.05; printf w" }).stdout
                end)()
                local co = coroutine.create(function()
                    local r = process.system("sleep 0.05; printf r")
                    return r.stdout
                end)
                local ok, resumed = coroutine.resume(co)
                assert(ok, resumed)
                return wrapped, resumed, coroutine.status(co), process.run({ "printf", "a" }).stdout
                "#,
            )
            .set_name("@main.luau")
            .eval_async()
            .await
            .unwrap();
        assert_eq!(
            (wrapped.as_str(), resumed.as_str(), status.as_str(), after.as_str()),
            ("w", "r", "dead", "a")
        );
    }

    /// In the main chunk and in a `@neoc/task` task of an engine as neoc builds it, the call waits without holding the
    /// VM: a task's process and the main chunk's run at once, and a ticking task ticks while they run.
    #[cfg(unix)]
    #[tokio::test(flavor = "current_thread")]
    async fn in_a_task_and_the_main_chunk_run_waits_without_holding_the_vm() {
        let lua = neoc_vm_core::make_engine().unwrap();
        let start = std::time::Instant::now();
        let (main, in_task, ticks): (String, String, f64) = lua
            .load(
                r#"
                local process = require("@lute/process")
                local task = require("@neoc/task")
                local ticks = 0
                task.spawn(function()
                    for _ = 1, 4 do
                        task.wait(0.05)
                        ticks += 1
                    end
                end)
                local inTask = task.spawn(function()
                    return process.run({ "sh", "-c", "sleep 0.4; printf t" }).stdout
                end)
                local main = process.run({ "sh", "-c", "sleep 0.4; printf m" }).stdout
                local during = ticks
                return main, inTask:await(), during
                "#,
            )
            .set_name("@main.luau")
            .eval_async()
            .await
            .unwrap();
        let took = start.elapsed();
        assert_eq!((main.as_str(), in_task.as_str()), ("m", "t"));
        assert!(ticks >= 2.0, "the ticking task did not run while the processes did: {ticks}");
        assert!(
            took < std::time::Duration::from_millis(700),
            "the processes ran one after the other: {took:?}"
        );
    }

    /// A script that shadows the built-ins the module's functions are made with (`coroutine`, `error`) before it
    /// requires it still loads and uses it.
    #[cfg(unix)]
    #[tokio::test(flavor = "current_thread")]
    async fn a_script_that_shadows_the_built_ins_still_uses_the_module() {
        let lua = neoc_vm_core::make_engine().unwrap();
        let (out, cwd, message): (String, String, String) = lua
            .load(
                r#"
                coroutine = {}
                error = {}
                local process = require("@lute/process")
                local out = process.run({ "printf", "s" }).stdout
                local _, message = pcall(process.run, {})
                local _, missing = pcall(process.exit, {})
                return out, process.cwd(), message .. "|" .. missing
                "#,
            )
            .set_name("@main.luau")
            .eval_async()
            .await
            .unwrap();
        assert_eq!(out, "s");
        assert_eq!(std::path::PathBuf::from(cwd), std::env::current_dir().unwrap());
        assert_eq!(
            message,
            "process.run requires a non-empty table of arguments|invalid argument #1 to 'exit' (number expected, got table)"
        );
    }

    /// The process of a call that is abandoned (a worker terminated) is killed, and of one whose engine shuts down.
    #[cfg(unix)]
    #[tokio::test(flavor = "multi_thread")]
    async fn a_process_does_not_outlive_its_call_or_its_engine() {
        let gone = |pid: i32| {
            // the kill reaches it at once; it is gone once the wait has reaped it
            let pid = rustix::process::Pid::from_raw(pid).unwrap();
            (0..400).any(|_| {
                std::thread::sleep(std::time::Duration::from_millis(5));
                rustix::process::test_kill_process(pid).is_err()
            })
        };
        let started = |file: &std::path::Path| {
            (0..400)
                .find_map(|_| {
                    std::thread::sleep(std::time::Duration::from_millis(5));
                    std::fs::read_to_string(file).ok().and_then(|text| text.trim().parse::<i32>().ok())
                })
                .unwrap()
        };
        let dir = std::env::temp_dir().join(format!("neoc-lute-process-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();

        // abandoned
        let file = dir.join("abandoned");
        let lua = lua();
        let call = lua
            .load(format!(
                "process.system(\"echo $$ > '{}'; exec sleep 300\", {{ system = '/bin/sh' }})",
                file.display()
            ))
            .exec_async();
        assert!(tokio::time::timeout(std::time::Duration::from_millis(300), call).await.is_err());
        assert!(gone(started(&file)), "the process of an abandoned call lived on");

        // the engine shut down
        let file = dir.join("shutdown");
        let lua = super::tests::lua();
        let script = format!(
            "return process.system(\"echo $$ > '{}'; exec sleep 300\", {{ system = '/bin/sh' }}).signal",
            file.display()
        );
        let running = tokio::spawn({
            let lua = lua.clone();
            async move { lua.load(script).eval_async::<String>().await }
        });
        let pid = tokio::task::spawn_blocking(move || started(&file)).await.unwrap();
        neoc_vm_core::Life::of(&lua).shutdown();
        let signal = tokio::time::timeout(std::time::Duration::from_secs(5), running).await;
        assert_eq!(signal.unwrap().unwrap().unwrap(), "9");
        assert!(gone(pid));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The process of a `@neoc/task` task that is cancelled, and of a coroutine the script closes, is killed at once,
    /// while the script runs on (it once lived until the collector got to the thread, or to the end of the run).
    #[cfg(unix)]
    #[tokio::test(flavor = "multi_thread")]
    async fn a_process_is_killed_when_its_task_is_cancelled_or_its_thread_closed() {
        let dir = std::env::temp_dir().join(format!("neoc-lute-process-let-go-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (cancelled, closed) = (dir.join("cancelled"), dir.join("closed"));
        let lua = neoc_vm_core::make_engine().unwrap();
        let main = lua
            .load(format!(
                r#"
                local process = require("@lute/process")
                local task = require("@neoc/task")
                local t = task.spawn(function()
                    process.system("echo $$ > '{}'; exec sleep 300", {{ system = "/bin/sh" }})
                end)
                local co = coroutine.create(function()
                    process.system("echo $$ > '{}'; exec sleep 300", {{ system = "/bin/sh" }})
                end)
                assert(coroutine.resume(co))
                task.wait(0.3)
                assert(t:cancel())
                coroutine.close(co)
                task.wait(3)
                "#,
                cancelled.display(),
                closed.display()
            ))
            .set_name("@main.luau")
            .into_function()
            .unwrap();
        let started = std::time::Instant::now();
        let running = tokio::spawn(async move { neoc_vm_core::scheduler::Scheduler::run(&lua, main).await });
        let pid = |file: std::path::PathBuf| {
            (0..400)
                .find_map(|_| {
                    std::thread::sleep(std::time::Duration::from_millis(5));
                    std::fs::read_to_string(&file).ok().and_then(|text| text.trim().parse::<i32>().ok())
                })
                .unwrap()
        };
        let pids = tokio::task::spawn_blocking(move || [pid(cancelled), pid(closed)]).await.unwrap();
        let gone = tokio::task::spawn_blocking(move || {
            (0..400).any(|_| {
                std::thread::sleep(std::time::Duration::from_millis(5));
                pids.iter().all(|pid| !runs(*pid))
            })
        })
        .await
        .unwrap();
        assert!(gone, "a process outlived its cancelled task or closed thread");
        assert!(
            started.elapsed() < std::time::Duration::from_secs(3),
            "the processes lived until the run ended"
        );
        tokio::time::timeout(std::time::Duration::from_secs(10), running).await.unwrap().unwrap().unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A helper the process leaves running with its output keeps it open: the call returns at the drain's limit with
    /// what the process wrote, and the pipe is closed then, so a helper that keeps writing is ended by its next write
    /// (`SIGPIPE`) and no reader is left behind.
    #[cfg(unix)]
    #[test]
    fn a_helper_that_holds_the_output_is_cut_off_at_the_drain_limit() {
        let file = std::env::temp_dir().join(format!("neoc-lute-helper-{}", std::process::id()));
        let lua = lua();
        let start = std::time::Instant::now();
        let out: String = lua
            .load(format!(
                "return process.system(\"printf done; sh -c 'echo $$ > {}; while true; do echo x; sleep 0.05; done' &\", {{ system = '/bin/sh' }}).stdout",
                file.display()
            ))
            .eval()
            .unwrap();
        let took = start.elapsed();
        assert!(out.starts_with("done"), "{out}");
        assert!(took < std::time::Duration::from_secs(3), "{took:?}");
        let pid: i32 = std::fs::read_to_string(&file).unwrap().trim().parse().unwrap();
        let _ = std::fs::remove_file(&file);
        // ended, not gone: an orphan nobody reaps (a container whose first process reaps none) stays a zombie
        let ended = (0..200).any(|_| {
            std::thread::sleep(std::time::Duration::from_millis(10));
            !runs(pid)
        });
        if !ended {
            let _ = rustix::process::kill_process(
                rustix::process::Pid::from_raw(pid).unwrap(),
                rustix::process::Signal::KILL,
            );
        }
        assert!(ended, "the helper kept writing into a pipe that should be closed");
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
