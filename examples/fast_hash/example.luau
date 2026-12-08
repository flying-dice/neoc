-- cargo's own output first: `cargo build --release` is the only build step. LUA_CPATH does the same from outside.
package.cpath = "./target/release/lib?.dylib;./target/release/lib?.so;" .. package.cpath

-- a native library brings no Luau types for luau-lsp to find, so a strict script says its type where it requires it,
-- as src/lib.rs declares it
type FastHash = {
    version: string,
    xxh3: (data: string | buffer, seed: number?) -> string,
    bucket: (data: string | buffer, buckets: number) -> number,
}
local fast_hash = require("fast_hash") :: FastHash

print(fast_hash.xxh3("hello"), fast_hash.bucket("user:42", 8), fast_hash.version)
