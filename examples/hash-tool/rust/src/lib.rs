// hash_tool: the native module of the hash-tool app (an mlua cdylib) over the `sha2` crate.
//
// #[mlua::lua_module] makes the luaopen_hash_tool entry point that require("hash_tool") calls. The function
// name below IS the module name: it must match the [lib] name in Cargo.toml.
//
// FFI rules: mlua turns a Rust panic into a Lua error, but don't lean on it. No unwrap or expect in a callback:
// return LuaResult and let the error raise in Lua, never unwind across the FFI line.
use mlua::prelude::*;
use sha2::{Digest, Sha256};
use std::{fmt::Write, fs, io};

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut out, b| {
        let _ = write!(out, "{b:02x}");
        out
    })
}

#[mlua::lua_module]
pub fn hash_tool(lua: &Lua) -> LuaResult<LuaTable> {
    let exports = lua.create_table()?;
    // Prove the load from Lua: print(require("hash_tool").version)
    exports.set("version", env!("CARGO_PKG_VERSION"))?;

    // sha256_file(path) -> hex digest, the same line `sha256sum` prints. The file is read here, in Rust: the app
    // needs no std:fs, only the permission to load this module (which has the process's full power). Returning Err
    // raises a Lua error the caller can pcall.
    let sha256_file = lua.create_function(|_, path: String| {
        let mut file = fs::File::open(&path).map_err(|e| LuaError::runtime(format!("{path}: {e}")))?;
        let mut hasher = Sha256::new();
        io::copy(&mut file, &mut hasher).map_err(|e| LuaError::runtime(format!("{path}: {e}")))?;
        Ok(hex(&hasher.finalize()))
    })?;
    exports.set("sha256_file", sha256_file)?;

    Ok(exports)
}

// The one line neoc asks for: it exports neoc_module_abi, so a library built for another neoc, Luau or mlua is
// refused with both versions named instead of failing in the middle of a call.
neoc_module::abi!();
