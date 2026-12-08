// fast_hash: a native module for neoc and NeoCloud over the `xxhash-rust` crate, written the way every module
// repository writes one (https://github.com/flying-dice/neoc-module-template).
//
// #[mlua_ir::module("fast_hash")] declares the API; neoc_module::module!(fast_hash, api) makes the luaopen_fast_hash
// entry that require("@fast_hash") calls and the neoc_module_abi that tells neoc which neoc, Luau and mlua the library
// was built for. The name in both IS the module name: it must match the [lib] name in Cargo.toml.
//
// FFI rules: mlua turns a Rust panic into a Lua error, but don't lean on it. No unwrap or expect in a function Lua
// calls: return mlua::Result and let the error raise in Lua, never unwind across the FFI line.
use neoc_module::{mlua, mlua_ir};

/// Fast, stable hashes of text, over the `xxhash-rust` crate.
#[mlua_ir::module("fast_hash")]
mod api {
    use super::{mlua, mlua_ir};
    use mlua_ir::Bytes;
    use xxhash_rust::xxh3::{xxh3_64, xxh3_64_with_seed};

    /// The library's version. Prove the load from Lua: `print(require("@fast_hash").version)`.
    #[allow(non_upper_case_globals)]
    pub const version: &str = env!("CARGO_PKG_VERSION");

    /// The 64-bit XXH3 hash of `data` as 16 lowercase hex digits. Strings in Luau are bytes, so it takes bytes.
    ///
    /// ```luau
    /// assert(fast_hash.xxh3("hello") == "9555e8555c62dcfd")
    /// ```
    pub fn xxh3(data: Bytes, seed: Option<u64>) -> String {
        let hash = match seed {
            Some(seed) => xxh3_64_with_seed(&data.0, seed),
            None => xxh3_64(&data.0),
        };
        format!("{hash:016x}")
    }

    /// A stable shard for a key, from 1 to `buckets`. Returning Err raises a Lua error the caller can pcall.
    ///
    /// ```luau
    /// assert(fast_hash.bucket("user:42", 8) == 3)
    /// ```
    pub fn bucket(data: Bytes, buckets: u64) -> mlua::Result<u64> {
        if buckets == 0 {
            return Err(mlua::Error::runtime("bucket: buckets must be at least 1"));
        }
        Ok(xxh3_64(&data.0) % buckets + 1)
    }
}

neoc_module::module!(fast_hash, api);
