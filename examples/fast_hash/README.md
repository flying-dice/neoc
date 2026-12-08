# fast_hash

A native module for neoc and NeoCloud: a Rust `cdylib` over the [`xxhash-rust`](https://crates.io/crates/xxhash-rust)
crate, written with `neoc init --kind rust-lib`.

```lua
local fast_hash = require("@fast_hash")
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

`.luaurc` names cargo's output as the alias `fast_hash`, `example.luau` requires it, and `neoc.json` is
`{ "allow": ["fast_hash"] }`:

```json
{ "aliases": { "fast_hash": "./target/release/libfast_hash" } }
```

```lua
local fast_hash = require("@fast_hash") :: FastHash
```

A native library brings no Luau types that luau-lsp can find, so the script declares the library's type (`type FastHash
= { ... }`, as `src/lib.rs` has it) and gives it where it requires the library: the rest of the script then
type-checks in strict mode.

- `require("@fast_hash")` is Luau's require-by-string: the alias leads to `./target/release/libfast_hash`, and
  `require` adds this platform's extension (`.dylib` on macOS, `.so` on Linux), so there is no copy step. The module is
  the file's name without cargo's `lib`. A bare `require("fast_hash")` never finds a library, whatever `LUA_CPATH`
  says: the error says how to add the alias.
- A native module has the process's full power, so it is **allowed by its bare name**: `"allow": ["fast_hash"]` in
  `neoc.json`, or `--allow fast_hash`, or "allow always" at the prompt (which writes `neoc.json`).
- **Using it from another project**: allow `fast_hash` there and give that project an alias to this build
  (`{ "aliases": { "fast_hash": "../fast_hash/target/release/libfast_hash" } }`), or copy the library beside the
  program as `fast_hash.dylib` (`.so`) and require `./fast_hash`.
- **Distributing**: `neoc compile` packs the libraries an app allows, where its aliases or paths reach them, into one
  executable (see [`hash-tool`](../hash-tool)). A zip, tar.gz or folder run with `neoc run` carries no native library:
  one that holds `libfast_hash.<ext>` is refused (an app's native libraries will travel in its `.app.ntar`,
  [NEOC-767](https://flying-dice.atlassian.net/browse/NEOC-767)). `neoc bundle` never includes a native library. A
  library is built for **one** neoc: after updating neoc, rebuild it (the refusal names both versions).

## In NeoCloud

Not yet. A node used to install the libraries its operator put where the node's `LUA_CPATH` named; that lookup is
retired ([NEOC-728](https://flying-dice.atlassian.net/browse/NEOC-728)). A node reads no `LUA_CPATH`, offers no native
module, refuses a grant of one, and refuses an app whose folder, archive or bundle holds a `.so`/`.dylib`. NeoCloud loads
native modules again once an app carries its own in its `.app.ntar`
([NEOC-768](https://flying-dice.atlassian.net/browse/NEOC-768)). See "Native modules" in the
[NeoCloud README](../../crates/neocloud/README.md).

## Files

- `Cargo.toml`: the package, the library and the Lua module share one name. `neoc-module`, a path to this repository's
  crate (the examples use a relative path), is the one pin: it brings the neoc's mlua and mlua-ir, and the default
  `module` feature is mlua's module mode. `[workspace]` keeps the crate out of any workspace around it. Don't set
  `panic = "abort"`.
- `src/lib.rs`: the API as an mlua-ir module, `#[mlua_ir::module("fast_hash")] mod api { ... }`, then
  `neoc_module::module!(fast_hash, api);`, which makes the `luaopen_fast_hash` that `require` calls and the
  `neoc_module_abi` that says which neoc, Luau and mlua it was built for.
- `.cargo/config.toml`: on macOS, `-undefined dynamic_lookup`, as the Luau C API is left to the host.
- `neoc.json` (`allow`), `.luaurc` (the alias to cargo's output), `example.luau` (requires `@fast_hash`).

Footguns: the name must match in `[lib] name`, `src/lib.rs` (`mlua_ir::module` and `module!`), the alias and `neoc.json`; `RUSTFLAGS` in the
environment replaces `.cargo/config.toml`'s flags; don't `unwrap`/`expect` in a function Lua calls.
