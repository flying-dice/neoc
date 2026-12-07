//! Unit tests of `lib.rs`: the module's table and its functions, variant by variant.

use super::{exit_code, home_from, open};
use neoc_vm_core::lute::LuteError;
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
    assert_eq!(stdout(r#"return process.system("echo named", { system = "/bin/sh" }).stdout"#), "named\n");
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

/// `execPath` gives the path found, or, when finding it failed (on Linux, a `/proc/self/exe` the system will not read),
/// Lute's error with libuv's text for why.
#[test]
fn exec_path_is_the_path_found_or_lutes_error() {
    assert_eq!(super::exec_path_of(&Ok(b"/bin/neoc".to_vec())).ok(), Some(&b"/bin/neoc"[..]));
    match super::exec_path_of(&Err("operation not permitted".into())) {
        Err(LuteError::Located(message)) => {
            assert_eq!(message, "Failed to get executable path: operation not permitted");
        }
        _ => panic!("a path not found was not refused in Lute's words"),
    }
}

/// `HOME` answers when it is set, and the account is asked only then; with neither, Lute's error.
#[test]
fn home_is_the_variable_then_the_account_then_lutes_error() {
    let asked = std::cell::Cell::new(false);
    let account = || {
        asked.set(true);
        Some(b"/from/the/account".to_vec())
    };
    assert_eq!(home_from(Some(b"/from/home".to_vec()), account).ok().as_deref(), Some(&b"/from/home"[..]));
    assert!(!asked.get(), "the account was asked though HOME is set");
    // set but empty still answers, as `uv_os_homedir` takes it
    assert_eq!(home_from(Some(Vec::new()), account).ok().as_deref(), Some(&b""[..]));
    assert_eq!(home_from(None, account).ok().as_deref(), Some(&b"/from/the/account"[..]));
    assert!(asked.get());
    match home_from(None, || None) {
        Err(LuteError::Located(message)) => {
            assert_eq!(message, "failed to get home directory: no such file or directory");
        }
        _ => panic!("no home was not refused in Lute's words"),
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
            "local r = process.run({ 'sh', '-c', 'printf \"a\\r\\nb\"; printf \"e\\r\\nf\" >&2; exit 3' }) \
             return r.ok, r.exitcode, r.stdout, r.stderr, r.signal",
        )
        .eval()
        .unwrap();
    // each `\r\n` made `\n` in both streams
    assert_eq!((ok, code, out.as_str(), err.as_str(), signal), (false, 3.0, "a\nb", "e\nf", None));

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

/// An empty `cwd` is no folder, as Lute's `if (!opts.cwd.empty())` has it: the program runs in neoc's own.
#[cfg(unix)]
#[test]
fn an_empty_cwd_runs_the_program_in_the_working_folder() {
    let out: String =
        lua().load(r#"return process.run({ "pwd", "-P" }, { cwd = "" }).stdout"#).eval().unwrap();
    let here = std::env::current_dir().unwrap().canonicalize().unwrap();
    assert_eq!(out, format!("{}\n", here.display()));
}

/// Strings reach the system as Lute's C reads them, up to their first NUL byte: an argument of `run`, and the name
/// `env` is indexed with.
#[cfg(unix)]
#[test]
fn an_argument_and_a_variable_name_end_at_their_first_nul() {
    let lua = lua();
    let out: String = lua.load(r#"return process.run({ "printf", "[%s]", "a\0b" }).stdout"#).eval().unwrap();
    assert_eq!(out, "[a]");
    let (cut, path): (Option<String>, Option<String>) =
        lua.load(r#"return process.env["PATH\0x"], process.env.PATH"#).eval().unwrap();
    assert!(path.is_some(), "the test runs with no PATH");
    assert_eq!(cut, path);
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
    for (code, message) in [
        ("process.env['A=B'] = 'x'", "Failed to set environment variable: invalid argument"),
        ("process.env[''] = 'x'", "Failed to set environment variable: invalid argument"),
        ("process.env['A=B'] = nil", "Failed to set environment variable: invalid argument"),
        ("process.env.X = {}", "invalid argument #3 to '__newindex' (string expected, got table)"),
        ("process.env[{}] = 'x'", "invalid argument #2 to '__newindex' (string expected, got table)"),
        ("return process.env[true]", "invalid argument #2 to '__index' (string expected, got boolean)"),
    ] {
        assert_eq!(caught(&lua, code), format!("main.luau:1: {message}"), "{code}");
    }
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
    assert!(took < std::time::Duration::from_millis(700), "the processes ran one after the other: {took:?}");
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
    assert!(started.elapsed() < std::time::Duration::from_secs(3), "the processes lived until the run ended");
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
        (
            "process.run({ 'echo' }, { env = { A = {} } })",
            "invalid argument #-1 to 'run' (string expected, got table)",
        ),
        (
            "process.run({ 'echo' }, { env = { [true] = 'x' } })",
            "invalid argument #-2 to 'run' (string expected, got boolean)",
        ),
        (
            "process.system('echo', { env = { [true] = 'x' } })",
            "invalid argument #-2 to 'system' (string expected, got boolean)",
        ),
        ("process.system('echo', { stdio = 'loud' })", "Invalid stdio kind: loud"),
        ("process.system('echo', 'x')", "process options must be a table"),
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

/// `env_var` is the variable as `process.env` leaves it, for the other modules (`@lute/net` reads its proxies so).
#[test]
fn env_var_is_the_environment_as_the_script_left_it() {
    let lua = lua();
    assert_eq!(super::env_var("NEOC_LUTE_PROCESS_ENV_VAR_TEST"), None);
    lua.load("process.env.NEOC_LUTE_PROCESS_ENV_VAR_TEST = 'set'").exec().unwrap();
    assert_eq!(super::env_var("NEOC_LUTE_PROCESS_ENV_VAR_TEST").as_deref(), Some(&b"set"[..]));
    lua.load("process.env.NEOC_LUTE_PROCESS_ENV_VAR_TEST = nil").exec().unwrap();
    assert_eq!(super::env_var("NEOC_LUTE_PROCESS_ENV_VAR_TEST"), None);
}

/// The variable that tells a child of [`in_a_child`] what to do; the child tests do nothing without it.
const CHILD: &str = "NEOC_LUTE_PROCESS_CHILD";

/// Runs the ignored test `test` (its path in the crate: `tests::exit_child`) alone, through `command` (a test binary,
/// or what starts one, with what the child is to inherit), in a child process with [`CHILD`] set to `what`, for what
/// would end or change this whole program (an exit, the working folder, its environment): its exit status and what it
/// printed.
pub(crate) fn in_a_child(
    mut command: std::process::Command,
    test: &str,
    what: &str,
) -> (Option<i32>, String) {
    let out = command
        .args(["--exact", test, "--ignored", "--nocapture", "--test-threads=1"])
        .env(CHILD, what)
        .output()
        .unwrap();
    (out.status.code(), String::from_utf8_lossy(&out.stdout).into_owned())
}

/// This test binary, to run a child test of it with [`in_a_child`].
pub(crate) fn this_binary() -> std::process::Command {
    std::process::Command::new(std::env::current_exe().unwrap())
}

/// Whether this is the child [`in_a_child`] started for a test; a child test does nothing otherwise.
pub(crate) fn in_the_child() -> bool {
    std::env::var_os(CHILD).is_some()
}

/// In a child: a script that starts a long process on a task, prints, and exits with the code in [`CHILD`] (a Luau
/// expression after a `|`, and before it the file the process writes its id to).
#[test]
#[ignore = "run in a child process by exit_ends_the_program_with_the_code_given"]
fn exit_child() {
    let Ok(what) = std::env::var(CHILD) else { return };
    let (pid_file, code) = what.split_once('|').unwrap();
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    runtime.block_on(async {
        let lua = neoc_vm_core::make_engine().unwrap();
        let script = format!(
            r#"
            local process = require("@lute/process")
            local task = require("@neoc/task")
            task.spawn(function()
                process.system("echo $$ > '{pid_file}'; exec sleep 300", {{ system = "/bin/sh" }})
            end)
            task.wait(0.3)
            print("before")
            process.exit({code})
            "#
        );
        let main = lua.load(script).set_name("@main.luau").into_function().unwrap();
        let _ = neoc_vm_core::scheduler::Scheduler::run(&lua, main).await;
    });
}

/// `exit` ends the program with the code given (none is 0; a number is truncated toward zero, a numeric string read as
/// one), writes out what was printed, and kills the processes the script started.
#[cfg(unix)]
#[test]
fn exit_ends_the_program_with_the_code_given() {
    let dir = std::env::temp_dir().join(format!("neoc-lute-exit-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for (code, status) in [("", 0), ("3", 3), ("2.9", 2), ("'4'", 4)] {
        let pid_file = dir.join(format!("{status}.pid"));
        let (got, stdout) =
            in_a_child(this_binary(), "tests::exit_child", &format!("{}|{code}", pid_file.display()));
        assert_eq!(got, Some(status), "exit({code}): {stdout}");
        assert!(stdout.contains("before\n"), "what was printed before exit({code}) was lost: {stdout}");
        let pid: i32 = std::fs::read_to_string(&pid_file).unwrap().trim().parse().unwrap();
        let gone = (0..200).any(|_| {
            std::thread::sleep(std::time::Duration::from_millis(10));
            !runs(pid)
        });
        assert!(gone, "a process the script started outlived exit({code})");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// In a child: the working folder is removed, then `cwd` is asked for it.
#[test]
#[ignore = "run in a child process by cwd_fails_as_lute_words_it_once_the_folder_is_gone"]
fn cwd_child() {
    if !in_the_child() {
        return;
    }
    let dir = std::env::temp_dir().join(format!("neoc-lute-cwd-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::env::set_current_dir(&dir).unwrap();
    std::fs::remove_dir(&dir).unwrap();
    println!("[{}]", caught(&lua(), "process.cwd()"));
}

/// A working folder that was removed is refused in libuv's words, as Lute's `cwd` refuses it.
#[cfg(unix)]
#[test]
fn cwd_fails_as_lute_words_it_once_the_folder_is_gone() {
    let (status, stdout) = in_a_child(this_binary(), "tests::cwd_child", "1");
    assert_eq!(status, Some(0), "{stdout}");
    assert!(
        stdout.contains("[main.luau:1: failed to get current working directory: no such file or directory]"),
        "{stdout}"
    );
}

/// In a child that is a copy of this test binary: the copy is deleted, then `execPath` is asked for it.
#[test]
#[ignore = "run in a child process by exec_path_of_a_deleted_program_is_as_libuv_gives_it"]
fn exec_path_child() {
    if !in_the_child() {
        return;
    }
    std::fs::remove_file(std::env::current_exe().unwrap()).unwrap();
    let (ok, said): (bool, String) = lua().load("return pcall(process.execPath)").eval().unwrap();
    println!("[{ok}|{said}]");
}

/// The path of a program deleted since it started is as libuv gives it: an error on macOS (`realpath` fails), and the
/// kernel's `/proc/self/exe` on Linux, ending ` (deleted)`.
#[cfg(unix)]
#[test]
fn exec_path_of_a_deleted_program_is_as_libuv_gives_it() {
    let me = std::env::current_exe().unwrap();
    // beside this binary, so that the link below is on its file system
    let dir = me.parent().unwrap().join(format!("neoc-lute-exe-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let dir = dir.canonicalize().unwrap();
    let copy = dir.join("copy");
    // A second name for this binary, not a copy written out: Linux refuses to start a file that is open for writing
    // anywhere (`ETXTBSY`), and a sibling test that starts a process while a copy is written holds the copy open so
    // until that process's `exec`. A link opens nothing for writing.
    std::fs::hard_link(&me, &copy).unwrap();
    let (status, stdout) = in_a_child(std::process::Command::new(&copy), "tests::exec_path_child", "1");
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(status, Some(0), "{stdout}");
    if cfg!(target_vendor = "apple") {
        assert!(
            stdout.contains("[false|Failed to get executable path: no such file or directory]"),
            "{stdout}"
        );
    } else {
        assert!(stdout.contains(&format!("[true|{}/copy (deleted)]", dir.display())), "{stdout}");
    }
}

/// In a child started with `SIGCHLD` ignored: whether it was ignored when the child started and whether neoc handles
/// it after a run (Linux, from `/proc/self/status`), and what the run gave.
#[test]
#[ignore = "run in a child process by a_program_runs_though_neoc_was_started_with_sigchld_ignored"]
fn sigchld_child() {
    if !in_the_child() {
        return;
    }
    // bit 17 of the masks of ignored and of handled signals
    let signal_mask = |field: &str| {
        let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
        let mask = status.lines().find_map(|line| line.strip_prefix(field)).map_or("0", str::trim);
        u64::from_str_radix(mask, 16).unwrap() & (1 << 16) != 0
    };
    let ignored = signal_mask("SigIgn:");
    let (ok, out): (bool, String) =
        lua().load("local r = process.run({ 'sh', '-c', 'echo hi' }) return r.ok, r.stdout").eval().unwrap();
    println!("[{ignored}|{}|{ok}|{out}]", signal_mask("SigCgt:"));
}

/// A program runs and its result is read though neoc was started with `SIGCHLD` ignored, as it is in Lute: neoc
/// handles `SIGCHLD` before its first child, as libuv does, so Linux keeps the child for the wait to reap.
#[cfg(unix)]
#[test]
fn a_program_runs_though_neoc_was_started_with_sigchld_ignored() {
    let mut perl = std::process::Command::new("perl");
    perl.args(["-e", "$SIG{CHLD} = 'IGNORE'; exec @ARGV or die $!"]).arg(std::env::current_exe().unwrap());
    let (status, stdout) = in_a_child(perl, "tests::sigchld_child", "1");
    assert_eq!(status, Some(0), "{stdout}");
    if cfg!(target_os = "linux") {
        // ignored when it started, handled once it ran a program
        assert!(stdout.contains("[true|true|true|hi\n]"), "{stdout}");
    } else {
        assert!(stdout.contains("|true|hi\n]"), "{stdout}");
    }
}
