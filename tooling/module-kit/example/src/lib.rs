//! `require("kit_example")` gives `{ encode_ints = function(list) }`: a list of integers as a JSON array, the one
//! thing the kit's smoke test benches against OpenResty's cjson.

use mlua::prelude::*;

/// A list of integers as a compact JSON array.
fn encode_ints(list: &LuaTable) -> LuaResult<String> {
    let mut out = String::from("[");
    for i in 1..=list.raw_len() {
        if i > 1 {
            out.push(',');
        }
        out.push_str(&list.raw_get::<i64>(i)?.to_string());
    }
    out.push(']');
    Ok(out)
}

// luaopen_kit_example in the shipped library; a plain function for the unit tests, which embed Luau
#[cfg_attr(feature = "module", mlua::lua_module)]
pub fn kit_example(lua: &Lua) -> LuaResult<LuaTable> {
    let exports = lua.create_table()?;
    exports.set("encode_ints", lua.create_function(|_, list: LuaTable| encode_ints(&list))?)?;
    Ok(exports)
}

neoc_module::abi!();

// Unit tests beside the code, not counted by the coverage gates; they embed Luau, so the module feature is off.
#[cfg(all(test, not(feature = "module")))]
#[path = "lib_tests.rs"]
mod tests;
