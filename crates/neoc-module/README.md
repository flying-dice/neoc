# neoc-module

What a native neoc module adds to a plain mlua module: one line, `neoc_module::abi!();`.

A native module is an ordinary mlua `cdylib` that a script loads with `require("my_lib")`. neoc never builds it: `neoc
init --kind rust-lib` writes the files, `cargo build --release` builds it, and the script points `package.cpath` at cargo's
own output folder.

## Write it

```toml
# Cargo.toml
[lib]
name = "my_lib"            # the package name, this, and the Lua module are one identifier
crate-type = ["cdylib"]

[dependencies]
mlua = { version = "=0.12.2", features = ["luau", "module", "macros"] }   # exactly the neoc's mlua
neoc-module = { path = "../neoc/crates/neoc-module" }                      # the one that matches your neoc
```

```rust
// src/lib.rs
use mlua::prelude::*;

#[mlua::lua_module]
pub fn my_lib(lua: &Lua) -> LuaResult<LuaTable> {
    let exports = lua.create_table()?;
    exports.set("add", lua.create_function(|_, (a, b): (f64, f64)| Ok(a + b))?)?;
    Ok(exports)
}

neoc_module::abi!();
```

`#[mlua::lua_module]` makes `luaopen_my_lib` (the function's name is the module's). `abi!` makes `neoc_module_abi`, which
says which neoc, Luau and mlua the library was built for. mlua's `module` feature leaves the Luau C API to the `neoc`
that loads the library, so on macOS the linker has to be told (`.cargo/config.toml`, which cargo reads from the folder
it is run in and the ones above; `neoc init` writes it):

```toml
[target.'cfg(target_os = "macos")']
rustflags = ["-C", "link-args=-undefined dynamic_lookup"]
```

Don't set `panic = "abort"`: mlua turns a Rust unwind into a Lua error. Return `LuaResult` from callbacks, and don't
`unwrap` in them.

## Build and use it

```sh
cargo build --release          # target/release/libmy_lib.dylib (.so on Linux)
```

```lua
package.cpath = "./target/release/lib?.dylib;./target/release/lib?.so;" .. package.cpath
local my_lib = require("my_lib")
```

```json
{ "allow": ["my_lib"] }
```

`?` is the module name, so `require("my_lib")` opens `./target/release/libmy_lib.dylib` (or set `LUA_CPATH`, as in Lua). A module is allowed by its bare
name (`"allow"`, `--allow my_lib`, or "allow always" at the prompt): it has the process's full power. `neoc compile`
packs the libraries an app allows into its executable, and `neoc run app.zip` extracts those in an archive (which you confirm, as for any package's `allow`); both write
them to `~/.cache/neoc/native/<sha256>/` first.

## Versions

A module is built for one neoc: `neoc_module_abi` returns `neoc-module/<interface> luau/<release> mlua/<version>` and
neoc refuses a library whose string differs from its own: the error names both strings and says to rebuild against the matching `neoc-module` and pin `mlua` to this neoc's version. Rebuild against the matching `neoc-module`, with
the `mlua` pinned to the version in that string (`neoc_abi::MLUA`, which `neoc init` writes into `Cargo.toml`).
Linux and macOS only: mlua's module mode does not support Luau on Windows, so native modules are unsupported there. In module mode mlua does not support its
`send` and `async` features: a module's functions are plain, and it cannot hold a Lua value across threads.
