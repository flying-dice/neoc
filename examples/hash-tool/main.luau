-- hash-tool <file>...: print each file's SHA-256, as `sha256sum` does. The hashing is Rust (rust/src/lib.rs).
-- cargo's own output first: `cargo build --release --manifest-path rust/Cargo.toml` is the only build step
package.cpath = "./rust/target/release/lib?.dylib;./rust/target/release/lib?.so;" .. package.cpath

-- a native library brings no Luau types for luau-lsp to find, so a strict script says its type where it requires it,
-- as rust/src/lib.rs declares it
type HashTool = { version: string, sha256_file: (path: string) -> string }
local hash_tool = require("hash_tool") :: HashTool

local files = _NEOC_ARGS or {}
if #files == 0 then
    print(`hash-tool {hash_tool.version}: usage: hash-tool <file>...`)
else
    for _, path in files do
        local ok, digest = pcall(hash_tool.sha256_file, path)
        print(if ok then `{digest}  {path}` else `error: {string.match(tostring(digest), "[^\n]+")}`)
    end
end
