//! `require("hello_native")` gives `{ greet = function(name), add = function(a, b) }`.

use mlua::prelude::*;

#[mlua::lua_module]
pub fn hello_native(lua: &Lua) -> LuaResult<LuaTable> {
    let exports = lua.create_table()?;
    exports.set("greet", lua.create_function(|_, name: String| Ok(format!("hello, {name}")))?)?;
    exports.set("add", lua.create_function(|_, (a, b): (f64, f64)| Ok(a + b))?)?;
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
