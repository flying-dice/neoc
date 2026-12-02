// {{name}}: a native module for neoc (an mlua cdylib).
//
// #[mlua::lua_module] makes the luaopen_{{module}} entry point that require("{{module}}") calls. The function
// name below IS the module name: it must match the [lib] name in Cargo.toml.
//
// FFI rules: mlua turns a Rust panic into a Lua error, but don't lean on it. No unwrap or expect in a callback:
// return LuaResult and let the error raise in Lua, never unwind across the FFI line.
use mlua::prelude::*;

#[mlua::lua_module]
pub fn {{module}}(lua: &Lua) -> LuaResult<LuaTable> {
    let exports = lua.create_table()?;
    // Prove the load from Lua: print(require("{{module}}").version)
    exports.set("version", env!("CARGO_PKG_VERSION"))?;

    // Lua-callable Rust. Returning Err raises a Lua error the caller can pcall.
    let greet = lua.create_function(|_, who: String| {
        if who.is_empty() {
            return Err(LuaError::runtime("greet: name must not be empty"));
        }
        Ok(format!("hello, {who}"))
    })?;
    exports.set("greet", greet)?;

    Ok(exports)
}

// The one line neoc asks for: it exports neoc_module_abi, so a library built for another neoc, Luau or mlua is
// refused with both versions named instead of failing in the middle of a call.
neoc_module::abi!();
