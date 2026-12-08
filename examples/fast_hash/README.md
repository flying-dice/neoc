# fast_hash

A native module for neoc and NeoCloud: a Rust `cdylib` over the [`xxhash-rust`](https://crates.io/crates/xxhash-rust)
crate, written with `neoc init --kind rust-lib`.

```lua
local fast_hash = require("fast_hash")
fast_hash.xxh3("hello")           -- "9555e8555c62dcfd": the 64-bit XXH3 hash, 16 hex digits (optional second argument: a seed)
fast_hash.bucket("user:42", 8)    -- 3: a stable shard in 1..8 for a key
fast_hash.version                 -- "0.1.0"
```

## Prerequisites

- Rust, from <https://rustup.rs>. **neoc never runs cargo**: `neoc init` only wrote these files, so that cargo works.
- Linux or macOS. Windows is unsupported: mlua's module mode has no Luau there.

## Build

```sh
cargo build --release          # target/release/libfast_hash.dylib (.so on Linux)
```

## In neoc

```sh
neoc run example.luau          # 9555e8555c62dcfd   3   0.1.0
```

`example.luau` starts with one line and `neoc.json` is `{ "allow": ["fast_hash"] }`:

```lua
package.cpath = "./target/release/lib?.dylib;./target/release/lib?.so;" .. package.cpath
local fast_hash = require("fast_hash") :: FastHash
```

A native library brings no Luau types that luau-lsp can find, so the script declares the library's type (`type FastHash
= { ... }`, as `src/lib.rs` has it) and gives it where it requires the library: the rest of the script then
type-checks in strict mode.

- `package.cpath` is Lua's list of templates where `?` is the module name; cargo writes `lib<name>.<ext>`, so
  `lib?.dylib` and `lib?.so` point straight at cargo's output and there is no copy step. `require("fast_hash")` tries
  Luau files on `package.path` first, then each `package.cpath` template. It starts as `LUA_CPATH` (`;;` stands for
  the default `./?.so;./?.dylib`), so this works too, with no line in the script:
  `LUA_CPATH="$PWD/target/release/lib?.dylib;;" neoc run example.luau` (`.so` on Linux).
- A native module has the process's full power, so it is **allowed by its bare name**: `"allow": ["fast_hash"]` in
  `neoc.json`, or `--allow fast_hash`, or "allow always" at the prompt (which writes `neoc.json`).
- **Using it from another project**: allow `fast_hash` there and reach the build with `LUA_CPATH` or a `package.cpath`
  line pointing at this folder (`../fast_hash/target/release/lib?.dylib`), or copy `libfast_hash.dylib` beside the
  program as `fast_hash.dylib` (the default cpath is `./?.so` and `./?.dylib`).
- **Distributing**: a zip or tar.gz holding the app and `libfast_hash.<ext>` runs with `neoc run app.zip` (`.tgz` too); neoc extracts the
  library to `~/.cache/neoc/native/<sha256>/` and asks for permission as usual (and, once, to confirm the archive's `allow`). `neoc compile` packs the libraries an app
  allows into one executable (see [`hash-tool`](../hash-tool)). `neoc bundle` never includes a native library. A
  library is built for **one** neoc: after updating neoc, rebuild it (the refusal names both versions).

## In NeoCloud

NeoCloud apps cannot carry native files (a `.so`/`.dylib` in a folder, archive or bundle is refused: *native modules are
installed by the node operator*). The **operator** builds the library and installs it on the node, and each app is
**granted** it.

1. **Build and install** (operator). Put the build in a directory and start the node with `LUA_CPATH` naming it, as for
   any Lua: the module is the file name with the template's `lib`/extension removed.

   ```sh
   cargo build --release
   mkdir -p /opt/neocloud/native
   cp target/release/libfast_hash.so /opt/neocloud/native/              # .dylib on macOS
   echo '{ "summary": "XXH3 hashing and stable buckets" }' > /opt/neocloud/native/fast_hash.json   # optional, for the console
   LUA_CPATH='/opt/neocloud/native/lib?.so;/opt/neocloud/native/lib?.dylib;;' neocloud serve
   ```

   The node lists the folders of `LUA_CPATH` **at startup** and checks each library (it loads, was built for this
   neoc's ABI, exports its entry point); one that fails is logged (`native module skipped`) and left out. What it
   finds is offered as grantable modules of kind `native`. After adding or replacing a library, **restart the node**.
2. **Declare** it in the app's `neocloud.json`: `"apis": ["neocloud:http", "fast_hash"]`, and `require("fast_hash")`.
   Every app VM's `package.cpath` starts from the node's `LUA_CPATH`; no line is needed in the app.
3. **Grant** it (zero trust: a module nobody granted fails at `require` with *isn't granted to <app>*). In the console,
   the app's **Environment** page, *Add module*, group **Native**; or `neocloud deploy --grant-declared`; or
   `curl -X POST $URL/api/apps/<app>/grants/fast_hash`.
4. **Clusters**: each node has its own environment, so install the library and set `LUA_CPATH` on **every** node. The
   cluster view lists each node's native modules and flags nodes that are missing one; an app granted a module its
   node lacks fails to load there.

A worked deploy, with a Luau library as well, is [`neocloud-demo`](../neocloud-demo).

## Files

- `Cargo.toml`: the package, the library and the Lua module share one name. `neoc-module`, a path to this repository's
  crate (the examples use a relative path), is the one pin: it brings the neoc's mlua and mlua-ir, and the default
  `module` feature is mlua's module mode. `[workspace]` keeps the crate out of any workspace around it. Don't set
  `panic = "abort"`.
- `src/lib.rs`: the API as an mlua-ir module, `#[mlua_ir::module("fast_hash")] mod api { ... }`, then
  `neoc_module::module!(fast_hash, api);`, which makes the `luaopen_fast_hash` that `require` calls and the
  `neoc_module_abi` that says which neoc, Luau and mlua it was built for.
- `.cargo/config.toml`: on macOS, `-undefined dynamic_lookup`, as the Luau C API is left to the host.
- `neoc.json` (`allow`), `example.luau` (sets `package.cpath`).

Footguns: the name must match in `[lib] name`, `src/lib.rs` (`mlua_ir::module` and `module!`) and the `require`; `RUSTFLAGS` in the
environment replaces `.cargo/config.toml`'s flags; don't `unwrap`/`expect` in a function Lua calls.
