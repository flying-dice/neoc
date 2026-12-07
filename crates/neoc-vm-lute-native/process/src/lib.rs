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
/// killed first, and `std::process::exit` writes out Rust's `stdout` and C's (where `print` writes) as it ends.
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
            LuteError::Located(format!("failed to get current working directory: {}", uv::strerror(&error)))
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
        Ok(lua.create_string(home_from(env::get(HOME), account_home)?)?)
    })
}

/// The home folder from the variable's value (`HOME`, `USERPROFILE`) when it is set, and otherwise from the account
/// (asked only then), as `uv_os_homedir` looks; neither is Lute's error.
fn home_from(variable: Option<Vec<u8>>, account: impl FnOnce() -> Option<Vec<u8>>) -> LuteResult<Vec<u8>> {
    let Some(home) = variable.or_else(account) else {
        // coverage-unit-only except linux: neoc runs as a user id with no entry in the password database, and with
        // no `HOME`. Linux's black box runs it so in a container (`--user 4242:4242`); on macOS only root could start
        // neoc as another user id, and the features do not run as root. Unit test:
        // `tests::home_is_the_variable_then_the_account_then_lutes_error`
        return Err(LuteError::Located("failed to get home directory: no such file or directory".into()));
    };
    Ok(home)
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
/// on macOS (`realpath` of `_NSGetExecutablePath`, so a program deleted since it started is an error) and on Linux
/// (the kernel's `/proc/self/exe`, taken as it reads, so a deleted one ends ` (deleted)`), as the system gives it
/// elsewhere. Read once, as Lute caches it.
fn exec_path(lua: &Lua) -> mlua::Result<Function> {
    static PATH: OnceLock<Result<Vec<u8>, String>> = OnceLock::new();
    function(lua, |lua, ()| {
        let path = PATH.get_or_init(|| {
            let path = std::env::current_exe();
            // the standard library reads `/proc/self/exe` on Linux, already resolved, and the unresolved
            // `_NSGetExecutablePath` on Apple's systems
            #[cfg(target_vendor = "apple")]
            let path = path.and_then(std::fs::canonicalize);
            path.map(|path| uv::os_bytes(path.as_os_str())).map_err(|error| uv::strerror(&error))
        });
        Ok(lua.create_string(exec_path_of(path)?)?)
    })
}

/// The path `execPath` gives, from what finding it gave (the path, or libuv's text for why it failed), or Lute's error.
fn exec_path_of(found: &Result<Vec<u8>, String>) -> LuteResult<&[u8]> {
    match found {
        Ok(path) => Ok(path),
        Err(error) => Err(LuteError::Located(format!("Failed to get executable path: {error}"))),
    }
}

/// `args`: what is being run and its arguments, read-only, as Lute gives them from the script's path on (`lute run
/// script.luau a b` is `{"script.luau", "a", "b"}`): the invocation the host recorded before the script ran
/// ([`set_invocation`](neoc_vm_core::lute::set_invocation)), whatever the script has done to `_NEOC_ARGS` since.
fn args(lua: &Lua) -> mlua::Result<Table> {
    let args = lua.create_sequence_from(neoc_vm_core::lute::invocation(lua).unwrap_or_default())?;
    args.set_readonly(true);
    Ok(args)
}

#[cfg(test)]
#[path = "lib_tests.rs"]
mod tests;
