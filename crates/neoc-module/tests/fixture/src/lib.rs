//! `require("hello_native")` gives `{ greet = function(name), add = function(a, b), host_array = function(t),
//! build = "a" }`: `build` is `"b"` in the `build-b` variant, so a test can tell two copies apart.

use mlua::prelude::*;

#[mlua::lua_module]
pub fn hello_native(lua: &Lua) -> LuaResult<LuaTable> {
    let exports = lua.create_table()?;
    exports.set("greet", lua.create_function(|_, name: String| Ok(format!("hello, {name}")))?)?;
    exports.set("add", lua.create_function(|_, (a, b): (f64, f64)| Ok(a + b))?)?;
    exports.set("build", if cfg!(feature = "build-b") { "b" } else { "a" })?;
    // whether `t` carries the array metatable the host publishes: this module's own mlua has another one
    exports.set(
        "host_array",
        lua.create_function(|lua, t: LuaTable| {
            let host: Option<LuaTable> = lua.named_registry_value(neoc_module::ARRAY_METATABLE)?;
            Ok(host.is_some_and(|host| t.metatable() == Some(host)))
        })?,
    )?;
    Ok(exports)
}

// the variants built to be refused: a wrong `neoc_module_abi`, and none
#[cfg(any(feature = "stale-abi", feature = "no-abi"))]
use neoc_module as _;

#[cfg(not(any(feature = "stale-abi", feature = "no-abi")))]
neoc_module::abi!();

#[cfg(all(feature = "stale-abi", not(feature = "no-abi")))]
#[unsafe(no_mangle)]
pub extern "C" fn neoc_module_abi() -> *const std::os::raw::c_char {
    c"neoc-module/1 luau/1 mlua/0.0.0".as_ptr()
}
