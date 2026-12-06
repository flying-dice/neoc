//! `@lute/process`, as Lute's `lute/process/src/process.cpp` builds it (`luteopen_process`): a read-only table of
//! functions.
//!
//! Only what neoc implements is in the table, each as Lute's C++ behaves; the rest of Lute's (`run`, `system`,
//! `homedir`, `execPath`, `env`, `args`) is absent until it is built, not imitated.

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
    process.raw_set("exit", exit(lua)?)?;
    process.raw_set("cwd", cwd(lua)?)?;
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
        Ok(lua.create_string(os_bytes(dir.as_os_str()).as_ref())?)
    })
}

/// A path's bytes as the system holds them, on Unix.
#[cfg(unix)]
fn os_bytes(path: &std::ffi::OsStr) -> std::borrow::Cow<'_, [u8]> {
    use std::os::unix::ffi::OsStrExt as _;
    std::borrow::Cow::Borrowed(path.as_bytes())
}

/// A path's bytes on Windows: its UTF-8 form, as libuv converts it.
#[cfg(not(unix))]
fn os_bytes(path: &std::ffi::OsStr) -> std::borrow::Cow<'_, [u8]> {
    match path.to_string_lossy() {
        std::borrow::Cow::Borrowed(text) => std::borrow::Cow::Borrowed(text.as_bytes()),
        std::borrow::Cow::Owned(text) => std::borrow::Cow::Owned(text.into_bytes()),
    }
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
    fn the_table_is_read_only_and_holds_only_what_is_built() {
        let lua = mlua::Lua::new();
        let process = open(&lua).unwrap();
        assert!(process.is_readonly());
        assert!(process.get::<mlua::Function>("exit").is_ok());
        assert!(process.get::<mlua::Value>("run").unwrap().is_nil());
    }

    #[test]
    fn cwd_is_the_working_folder() {
        let lua = mlua::Lua::new();
        let process = open(&lua).unwrap();
        let cwd: String = process.get::<mlua::Function>("cwd").unwrap().call(()).unwrap();
        assert_eq!(std::path::PathBuf::from(cwd), std::env::current_dir().unwrap());
    }

    /// Refused as Lute's `luaL_optinteger` refuses it: a string after the calling line, which `pcall` catches.
    #[test]
    fn a_code_that_is_not_a_number_is_refused_as_lute_refuses_it() {
        let lua = mlua::Lua::new();
        lua.globals().set("process", open(&lua).unwrap()).unwrap();
        let (kind, error): (String, String) = lua
            .load("local _, e = pcall(function() process.exit({}) end) return typeof(e), e")
            .set_name("@main.luau")
            .eval()
            .unwrap();
        assert_eq!(kind, "string");
        assert_eq!(error, "main.luau:1: invalid argument #1 to 'exit' (number expected, got table)");
    }

    #[test]
    fn the_module_is_registered_at_lute_process() {
        assert!(neoc_vm_core::lute::module("process").is_some());
    }
}
