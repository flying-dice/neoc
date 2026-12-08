// hash_tool: the native module of the hash-tool app over the `sha2` crate, written the way every module repository
// writes one (https://github.com/flying-dice/neoc-module-template).
//
// #[mlua_ir::module("hash_tool")] declares the API; neoc_module::module!(hash_tool, api) makes the luaopen_hash_tool
// entry that require("@hash_tool") calls and the neoc_module_abi that tells neoc which neoc, Luau and mlua the library
// was built for. The name in both IS the module name: it must match the [lib] name in Cargo.toml.
//
// FFI rules: mlua turns a Rust panic into a Lua error, but don't lean on it. No unwrap or expect in a function Lua
// calls: return mlua::Result and let the error raise in Lua, never unwind across the FFI line.
use neoc_module::{mlua, mlua_ir};

/// SHA-256 of files, over the `sha2` crate.
#[mlua_ir::module("hash_tool")]
mod api {
    use super::mlua;
    use sha2::{Digest, Sha256};
    use std::{fmt::Write, fs, io};

    /// The library's version. Prove the load from Lua: `print(require("@hash_tool").version)`.
    #[allow(non_upper_case_globals)]
    pub const version: &str = env!("CARGO_PKG_VERSION");

    /// The SHA-256 of the file at `path` as hex, the digest `sha256sum` prints. The file is read here, in Rust: the
    /// app needs no @neoc/fs, only the permission to load this module (which has the process's full power). Returning
    /// Err raises a Lua error the caller can pcall.
    ///
    /// ```luau
    /// assert(not pcall(hash_tool.sha256_file, "no such file"))
    /// ```
    pub fn sha256_file(path: String) -> mlua::Result<String> {
        let mut file = fs::File::open(&path).map_err(|e| mlua::Error::runtime(format!("{path}: {e}")))?;
        let mut hasher = Sha256::new();
        io::copy(&mut file, &mut hasher).map_err(|e| mlua::Error::runtime(format!("{path}: {e}")))?;
        Ok(hasher.finalize().iter().fold(String::new(), |mut out, b| {
            let _ = write!(out, "{b:02x}");
            out
        }))
    }
}

neoc_module::module!(hash_tool, api);
