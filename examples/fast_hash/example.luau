-- cargo's own output first: `cargo build --release` is the only build step. LUA_CPATH does the same from outside.
package.cpath = "./target/release/lib?.dylib;./target/release/lib?.so;" .. package.cpath

local fast_hash = require("fast_hash")

print(fast_hash.xxh3("hello"), fast_hash.bucket("user:42", 8), fast_hash.version)
