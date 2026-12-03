// fast_hash: a native module for neoc and NeoCloud (an mlua cdylib) over the `xxhash-rust` crate.
//
// #[mlua::lua_module] makes the luaopen_fast_hash entry point that require("fast_hash") calls. The function
// name below IS the module name: it must match the [lib] name in Cargo.toml.
//
// FFI rules: mlua turns a Rust panic into a Lua error, but don't lean on it. No unwrap or expect in a callback:
// return LuaResult and let the error raise in Lua, never unwind across the FFI line.
use mlua::prelude::*;
use xxhash_rust::xxh3::{xxh3_64, xxh3_64_with_seed};

#[mlua::lua_module]
pub fn fast_hash(lua: &Lua) -> LuaResult<LuaTable> {
    let exports = lua.create_table()?;
    // Prove the load from Lua: print(require("fast_hash").version)
    exports.set("version", env!("CARGO_PKG_VERSION"))?;

    // xxh3(text, seed?) -> the 64-bit XXH3 hash as 16 lowercase hex digits. Strings in Luau are bytes, so take bytes.
    let xxh3 = lua.create_function(|_, (data, seed): (LuaString, Option<u64>)| {
        let bytes = data.as_bytes();
        let hash = match seed {
            Some(seed) => xxh3_64_with_seed(&bytes, seed),
            None => xxh3_64(&bytes),
        };
        Ok(format!("{hash:016x}"))
    })?;
    exports.set("xxh3", xxh3)?;

    // bucket(text, buckets) -> 1..=buckets: a stable shard for a key. Returning Err raises a Lua error the caller can pcall.
    let bucket = lua.create_function(|_, (data, buckets): (LuaString, u64)| {
        if buckets == 0 {
            return Err(LuaError::runtime("bucket: buckets must be at least 1"));
        }
        Ok(xxh3_64(&data.as_bytes()) % buckets + 1)
    })?;
    exports.set("bucket", bucket)?;

    Ok(exports)
}

// The one line neoc asks for: it exports neoc_module_abi, so a library built for another neoc, Luau or mlua is
// refused with both versions named instead of failing in the middle of a call.
neoc_module::abi!();
