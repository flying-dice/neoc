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
# the release of neoc you test with: the same tag as the binary (`neoc module abi` names the mlua above)
neoc-module = { git = "https://github.com/flying-dice/neoc", tag = "v0.2.0" }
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
`unwrap` in them. A `RUSTFLAGS` environment variable (CI often sets `-D warnings`) replaces `.cargo/config.toml`'s
`rustflags`, macOS link setting included. Unset it for the build, or put the setting in a `build.rs` instead:

```rust
fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        println!("cargo:rustc-cdylib-link-arg=-undefined");
        println!("cargo:rustc-cdylib-link-arg=dynamic_lookup");
    }
}
```

`neoc-module` needs Rust 1.85 or later (edition 2024), whatever toolchain neoc itself is built with.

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

## Test it with a released neoc

A module's repository needs no test host: the `neoc` binary of a release is the host, the same one that loads the
module in production. Each release (`https://github.com/flying-dice/neoc/releases/tag/vX.Y.Z`) has
`neoc-x86_64-unknown-linux-gnu`, `neoc-aarch64-unknown-linux-gnu`, `neoc-aarch64-apple-darwin`,
`neoc-x86_64-apple-darwin`, `SHA256SUMS` and `neoc-module-abi.txt`. Pin `neoc-module` at the same tag as the binary.

```sh
v=v0.2.0 target=aarch64-apple-darwin
curl -fsSLO "https://github.com/flying-dice/neoc/releases/download/$v/neoc-$target"
curl -fsSLO "https://github.com/flying-dice/neoc/releases/download/$v/SHA256SUMS"
grep " neoc-$target\$" SHA256SUMS | shasum -a 256 -c - && chmod +x "neoc-$target" && mv "neoc-$target" neoc
./neoc --version                    # version, commit and "module ABI: neoc-module/1 luau/... mlua/..."

cargo build --release --locked
mkdir -p mods && cp target/release/libmy_lib.dylib mods/my_lib.dylib     # .so on Linux
./neoc module check mods/my_lib.dylib       # reads the file, runs nothing: prints the ABI, or what is wrong (exit 1)
LUA_CPATH="$PWD/mods/?.dylib" ./neoc run 'tests/*.luau' --no-prompt --allow my_lib,std:io,std:time
```

A test is a Luau script that fails by raising: `assert`, `error`, or `lib:test` in a file named `*.test.lua` (a
`*.test.luau` file runs, but its `lib:test` summary does not yet fail the run). `--no-prompt` makes a module that is not
allowed a refusal, never a question; check that a run without `--allow my_lib` is refused too.

What a test has for the module's arguments and for measuring it:

- **Streams.** `std:io` readers and writers are userdata with methods, so a module that calls `read_all()` or
  `write(bytes)` on its argument takes them as they are. `io.from_string(text)` is an in-memory reader;
  `io.buffer()` is an in-memory writer whose `contents()` returns what was written. `std:fs`'s `open` and `create` give
  the same types over files.

  ```lua
  local io = require("std:io")
  local doc = assert(my_lib.decode(io.from_string("a = 1")))
  local sink = io.buffer()
  assert(my_lib.encode_to(doc, sink))
  print(sink:contents())
  ```

- **Timing.** `require("std:time").monotonic_ns()` is whole nanoseconds on the monotonic clock as a plain number, so a
  loop is timed without allocating: `local t0 = time.monotonic_ns() ... local ns = time.monotonic_ns() - t0`.
  `time.now()` gives an `Instant` with `elapsed():as_nanos()` for the same clock.
- **Profiling.** `NEOC_TRACE_ENDPOINT=<OTLP/HTTP URL> neoc run ...` exports the run's phases (engine set-up,
  execution) as OpenTelemetry spans. For where the time goes inside a call, run a sampling profiler (`perf record`,
  `samply record`) on `neoc run`: the module's own symbols are kept unless you strip them.
- **Empty arrays.** neoc and the module link separate copies of mlua, each with its own array metatable. neoc publishes
  its metatable in the Lua registry under `neoc.array_metatable` (`neoc_module::ARRAY_METATABLE`), and the tables
  that `lib:json`'s `to_table()` builds carry it. To tell an empty array from an empty table, compare the
  table's metatable by identity with `lua.array_metatable()` and with
  `lua.named_registry_value::<Option<LuaTable>>(neoc_module::ARRAY_METATABLE)?`. Arrays your module builds carry its own
  metatable, so neoc's JSON encoders do not see them as arrays. An empty one becomes `{}`.

### In CI

`.github/workflows/native-module-ci.yml` does all of the above on Linux x86-64 and arm64 and on macOS arm64 and x86-64:

```yaml
jobs:
  test:
    uses: flying-dice/neoc/.github/workflows/native-module-ci.yml@v0.2.0
    with:
      neoc-version: v0.2.0          # the release whose binary tests the module; pin neoc-module at the same tag
      module: my_lib                # the require name, the --allow name and lib<module>.<so|dylib>
      working-directory: .          # the folder with the module's Cargo.toml
      tests: tests/*.luau           # what `neoc run` runs (neoc expands the glob)
      allow: std:io,std:time        # modules the tests need besides the module itself
```

## Versions

A module is built for one neoc: `neoc_module_abi` returns `neoc-module/<interface> luau/<release> mlua/<version>` and
neoc refuses a library whose string differs from its own: the error names both strings and says to rebuild against the matching `neoc-module` and pin `mlua` to this neoc's version. Rebuild against the matching `neoc-module`, with
the `mlua` pinned to the version in that string (`neoc_abi::MLUA`, which `neoc init` writes into `Cargo.toml`).
Linux and macOS only: mlua's module mode does not support Luau on Windows, so native modules are unsupported there. In module mode mlua does not support its
`send` and `async` features: a module's functions are plain, and it cannot hold a Lua value across threads.
