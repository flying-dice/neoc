# neoc-module

What a native neoc module builds on: the mlua and mlua-ir NeoC builds with (one pin for both), the module entry and the
ABI marker neoc checks (`neoc_module::module!`), a Lua-serde bridge and test helpers. A module repository
(`flying-dice/neoc-vnd-<name>`) gets the rest from the module kit ([A module repository](#a-module-repository)).

A native module is an mlua `cdylib` that a script loads through an alias, `require("@my_lib")`. neoc never builds it:
`neoc init --kind rust-lib` writes the files, `cargo build --release` builds it, and the project's `.luaurc` names
cargo's own output as the alias.

## Write it

```toml
# Cargo.toml
[lib]
name = "my_lib"            # the package name, this, and the Lua module are one identifier
crate-type = ["cdylib"]

[features]
default = ["module"]
module = ["neoc-module/module"]   # mlua's module mode for the shipped library; off for unit tests that embed Luau

[dependencies]
# the one pin: the release of neoc you test with (the same tag as the binary), which brings its mlua and mlua-ir
neoc-module = { git = "https://github.com/flying-dice/neoc", tag = "v0.3.0" }
```

After changing the pin, record it with `cargo update -p neoc-module` and commit `Cargo.lock`: the kit builds `--locked`. The examples on this page, the walkthrough below included, need the v0.3.0 release.

```rust
// src/lib.rs
use neoc_module::{mlua, mlua_ir};

/// my_lib, a native module for neoc.
#[mlua_ir::module("my_lib")]
mod api {
    use super::mlua;

    /// The sum of `a` and `b`.
    ///
    /// ```luau
    /// assert(my_lib.add(1, 2) == 3)
    /// ```
    pub fn add(a: f64, b: f64) -> mlua::Result<f64> {
        Ok(a + b)
    }
}

neoc_module::module!(my_lib, api);
```

`#[mlua_ir::module]` declares the API, which the luau-lsp declarations are generated from. `module!` makes
`luaopen_my_lib` (the name is the module's, and must be the `[lib]` name) and `neoc_module_abi`, which says which neoc,
Luau and mlua the library was built for ([What neoc-module gives a module](#what-neoc-module-gives-a-module)). Add no
mlua of your own: a library and neoc share mlua's data, so neoc refuses one built with another. mlua's `module`
feature leaves the Luau C API to the `neoc` that loads the library, so on macOS the linker has to be told
(`.cargo/config.toml`, which cargo reads from the folder it is run in and the ones above; `neoc init` writes it):

```toml
[target.'cfg(target_os = "macos")']
rustflags = ["-C", "link-args=-undefined dynamic_lookup"]
```

Don't set `panic = "abort"`: mlua turns a Rust unwind into a Lua error. Return `mlua::Result` from the API's functions,
and don't `unwrap` in them. A `RUSTFLAGS` environment variable (CI often sets `-D warnings`) replaces `.cargo/config.toml`'s
`rustflags`, macOS link setting included. Unset it for the build, or put the setting in a `build.rs` instead:

```rust
fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        println!("cargo:rustc-cdylib-link-arg=-undefined");
        println!("cargo:rustc-cdylib-link-arg=dynamic_lookup");
    }
}
```

`neoc-module` needs Rust 1.88 or later (edition 2024; mlua 0.12 declares 1.88, and so do cucumber and gungraun, which a module repository's spec and unit benches use), whatever toolchain neoc itself is built with.

## Build and use it

```sh
cargo build --release          # target/release/libmy_lib.dylib (.so on Linux)
```

Map an alias to the library in `.luaurc` (or require it by relative path), and grant it by its own name:

```json
{ "aliases": { "my_lib": "./target/release/libmy_lib" } }
```

```lua
local my_lib = require("@my_lib")   -- or require("./target/release/libmy_lib")
```

```json
{ "allow": ["my_lib"] }
```

A native library resolves where a `.luau` file would: `<name>.so` on Linux, `<name>.dylib` on macOS, so the same alias
works on both; cargo's own `lib<name>` file is reached by naming it, as above. A module is allowed by the library's
name (`"allow"`, `--allow my_lib`, or "allow always" at the prompt), never by the alias: it has the process's full
power. A bare `require("my_lib")` never finds a library, and `LUA_CPATH` changes nothing: the error says how to add the
alias (retired after v0.3.0, NEOC-728). `neoc compile` packs the libraries an app allows into its executable, at the
path the app's alias reaches, and the executable writes them to `~/.cache/neoc/native/<sha256>/` when it starts and
reaches them through the app's own alias or path. A package (folder, `.zip`, `.tar.gz`) carries no library: `neoc run` refuses one that holds
any.

[The end-to-end guide for module authors](../../_docs/native-modules/neoc.md)

## Test it with a released neoc

A module's repository needs no test host: the `neoc` binary of a release is the host, the same one that loads the
module in production. Each release (`https://github.com/flying-dice/neoc/releases/tag/vX.Y.Z`) has
`neoc-x86_64-unknown-linux-gnu`, `neoc-aarch64-unknown-linux-gnu`, and `neoc-aarch64-apple-darwin`,
`SHA256SUMS` and `neoc-module-abi.txt`. Pin `neoc-module` at the same tag as the binary.
The example uses v0.3.0, the first release that loads a library through a `.luaurc` alias and has the `@neoc/*` modules; v0.2.0 predates both, so with it a test requires the library by bare name through `LUA_CPATH` and imports `std:io` and `std:time`.

```sh
v=v0.3.0 target=aarch64-apple-darwin
curl -fsSLO "https://github.com/flying-dice/neoc/releases/download/$v/neoc-$target"
curl -fsSLO "https://github.com/flying-dice/neoc/releases/download/$v/SHA256SUMS"
grep " neoc-$target\$" SHA256SUMS | shasum -a 256 -c - && chmod +x "neoc-$target" && mv "neoc-$target" neoc
./neoc --version                    # version, commit and "module ABI: neoc-module/1 luau/... mlua/..."

cargo build --release --locked
mkdir -p mods && cp target/release/libmy_lib.dylib mods/my_lib.dylib     # .so on Linux
./neoc module check mods/my_lib.dylib       # reads the file, runs nothing: prints the ABI, or what is wrong (exit 1)
echo '{ "aliases": { "my_lib": "./mods/my_lib" } }' > .luaurc      # tests: local my_lib = require("@my_lib")
for t in tests/*.luau tests/*.test.lua; do      # one script per run: neoc's flags first, then the script
  [ -e "$t" ] || continue                       # a pattern that matched nothing
  ./neoc run --no-prompt --allow my_lib,@neoc/io,@neoc/time,@neoc/test "$t" || exit 1
done
```

A test is a Luau script that fails by raising: `assert`, `error`, or `@neoc/test` in a file named `*.test.lua` (a
`*.test.luau` file runs, but its `@neoc/test` summary does not yet fail the run). `--no-prompt` makes a module that is not
allowed a refusal, never a question; check that a run without `--allow my_lib` is refused too.

What a test has for the module's arguments and for measuring it:

- **Streams.** `@neoc/io` readers and writers are userdata with methods, so a module that calls `read_all()` or
  `write(bytes)` on its argument takes them as they are. `io.from_string(text)` is an in-memory reader;
  `io.buffer()` is an in-memory writer whose `contents()` returns what was written. `@neoc/fs`'s `open` and `create` give
  the same types over files.

  ```lua
  local io = require("@neoc/io")
  local doc = assert(my_lib.decode(io.from_string("a = 1")))
  local sink = io.buffer()
  assert(my_lib.encode_to(doc, sink))
  print(sink:contents())
  ```

- **Timing.** `require("@neoc/time").monotonic_ns()` is whole nanoseconds on the monotonic clock as a plain number, so a
  loop is timed without allocating: `local t0 = time.monotonic_ns() ... local ns = time.monotonic_ns() - t0`.
  `time.now()` gives an `Instant` with `elapsed():as_nanos()` for the same clock.
- **Profiling.** `NEOC_TRACE_ENDPOINT=<OTLP/HTTP URL> neoc run ...` exports the run's phases (engine set-up,
  execution) as OpenTelemetry spans. For where the time goes inside a call, run a sampling profiler (`perf record`,
  `samply record`) on `neoc run`: the module's own symbols are kept unless you strip them.
- **Empty arrays.** neoc and the module link separate copies of mlua, each with its own array metatable. neoc publishes
  its metatable in the Lua registry under `neoc.array_metatable` (`neoc_module::ARRAY_METATABLE`), and the tables
  that `@neoc/json`'s `to_table()` builds carry it. To tell an empty array from an empty table, compare the
  table's metatable by identity with `lua.array_metatable()` and with
  `lua.named_registry_value::<Option<LuaTable>>(neoc_module::ARRAY_METATABLE)?`. Arrays your module builds carry its own
  metatable, so neoc's JSON encoders do not see them as arrays. An empty one becomes `{}`.

### In CI

A module repository's CI and release run NeoC's reusable workflows; see [A module repository](#a-module-repository).

## A module repository

A native module lives in its own repository, `flying-dice/neoc-vnd-<name>`, and develops, tests, benches and releases
with only what NeoC publishes: the module kit image, the `neoc-module` and `neoc-module-spec` crates, the release
binaries and two reusable workflows. Start one from the template,
[`flying-dice/neoc-module-template`](https://github.com/flying-dice/neoc-module-template) (made from
[`neoc-vnd-simd-json`](https://github.com/flying-dice/neoc-vnd-simd-json), the reference module); its README says
what to rename. Everything modules share comes from NeoC at the module's NeoC version, so a repository keeps only what
is its own and nothing drifts: the kit's `doctor --strict`, which CI runs first, refuses a repository that copies what
NeoC provides or leaves out a template file ([DRY rules](../../tooling/module-kit/README.md#dry-rules)).

```
Cargo.toml             cdylib + rlib; features: default = ["module"], module = ["neoc-module/module"];
                       neoc-module pinned (below), with features = ["serde"] if it wraps a serde format;
                       dev: neoc-module-spec (same pin), cucumber = "0.23", gungraun = "=0.20.1";
                       [[test]] spec and [[bench]] units, both harness = false
Cargo.lock             committed: everything builds --locked
.cargo/config.toml     the macOS link setting
src/lib.rs             use neoc_module::{mlua, mlua_ir}; #[mlua_ir::module("<name>")] mod api { ... }
                       neoc_module::module!(<name>, api);
src/<file>_tests.rs    unit tests, Luau embedded: #[cfg(all(test, not(feature = "module")))] #[path = ...] mod tests;
                       (module! adds the declarations and doc-example tests itself)
types/<name>.d.luau    luau-lsp declarations, generated from the schema, shipped in the release archive
features/*.feature     the module's own spec, in Gherkin (require, types and performance come with neoc-module-spec)
tests/spec.rs          the module's own steps and fixtures, then neoc_module_spec::run(env!("CARGO_MANIFEST_DIR"))
benches/units.rs       gungraun unit benches
bench/kit.toml         the module, its OpenResty references and the bench gate (max_ratio 1.5, warn_ratio 1.1)
bench/bench.lua        the operations, the same code under neoc and LuaJIT
bench/workloads.lua    (the pattern) the inputs, defined once for bench.lua, benches/units.rs and the size stories
.github/workflows/     ci.yml and release.yml, below, and nothing else
.agents/skills/         the neoc-module-dev and fd-build skills, submodules; .claude/skills/ links to each
README.md, LICENSE-*, .gitignore (target/, bench/out/)
```

The kit, its commands and kit.toml: [tooling/module-kit/README.md](../../tooling/module-kit/README.md).

### What neoc-module gives a module

```toml
[features]
default = ["module"]
module = ["neoc-module/module"]          # mlua's module mode, for the shipped library

[dependencies]
neoc-module = { git = "https://github.com/flying-dice/neoc", tag = "v0.3.0", features = ["serde"] }

[dev-dependencies]
neoc-module-spec = { git = "https://github.com/flying-dice/neoc", tag = "v0.3.0" }
cucumber = "0.23"
gungraun = "=0.20.1"
```

- **One pin.** `neoc_module::mlua` and `neoc_module::mlua_ir` are the mlua (the ABI's version) and mlua-ir NeoC
  builds with. mlua-ir's macros find themselves through `neoc-module` when the crate has no mlua-ir of its own, so a
  module writes `use neoc_module::{mlua, mlua_ir};` and depends on neither.
- **`neoc_module::module!(<name>, <api>)`**, after `#[mlua_ir::module("<name>")] mod <api> { ... }`: `pub fn
  <name>(lua) -> Table` (the module table, for unit tests and benches), `pub fn schema()` without the `module`
  feature (what the declarations are generated from; never in the shipped library), and with it `luaopen_<name>`
  and `neoc_module_abi`. In the unit tests (`cargo test --lib`, `module` off, neoc-module-spec a dev-dependency) it
  adds two tests: `types/<name>.d.luau` is what the schema generates (`NEOC_REGENERATE=1` writes it), and every
  function has a ```` ```luau ```` example that runs. A module writes neither.
- **Facts neoc and modules share**: `ARRAY_METATABLE` (the registry key of the array marker neoc publishes),
  `push_array_metatable(state)` (push it, inside `Lua::exec_raw`) and `MAX_DEPTH` (127: how deep a value may nest,
  `@neoc/json`'s limit and what serde_json reads back).
- **`mlua_ir::Null`** for a format's null: `pub const null: mlua_ir::Null = mlua_ir::Null;` exports the null light
  userdata, declared `unknown`.
- **Feature `serde`: `neoc_module::serde`**, a Lua-serde bridge on the raw Lua stack, for a module over a serde format
  crate. `encode(lua, value, &options, |slot| format::to_string(slot).map_err(|e| e.to_string()))` walks a table where
  it lies into the format's serializer; `decode(lua, &options, |push| push.value(deserializer))` pushes what the
  deserializer reports straight onto the stack. Both return `mlua::Result<Result<T, String>>` (outer: Lua failed,
  raise; inner: content, `nil, err`). `Options` holds the rules that differ by format: an empty table as a map or a
  sequence (the array marker is honoured either way), number keys as text or refused, NaN and the infinities
  refused or handed to the format, null as the null light userdata or refused, and the nesting limit
  (`MAX_DEPTH`); start from `Options::JSON`. No intermediate tree and no mlua reference per value: what made mlua's
  own bridge 2–4x slower than OpenResty's cjson.
- **Feature `testing`: `neoc_module::testing`**, for `src/*_tests.rs` and `benches/units.rs` (neoc-module-spec turns
  it on for them): `lua()`, a Lua state with the array marker published as neoc publishes it, and what `module!`'s
  tests call: `assert_declarations_current(&schema(), "types/<name>.d.luau")`, which fails naming the fix and, with
  `NEOC_REGENERATE=1`, writes them, and `run_doc_examples(&schema(), <name>)`, which requires a ```` ```luau ````
  example on every function and runs each with `require` returning the module table.

### What neoc-module-spec gives a module

The executable spec every module shares, as a dev-dependency at the same NeoC version: the cucumber-rs World
(`neoc_module_spec::Spec`), the kit's contract (`NEOC`, `SPEC_LIBRARY`, `SPEC_BENCH_REPORT`, `SPEC_CONFIG`,
`SPEC_MODULE`), the script runner and its one-line result protocol (`world.outcome(...)`, `world.value_text()`,
`world.message()`, `run_script(...)`), the Luau helpers, the fixtures a table cell cannot spell, and the steps every
module needs:

| steps | |
|---|---|
| `When I call <luau>`, `Then I get the value <luau>` | any call, its result compared in Luau |
| `Then I get nil and a message [mentioning "..."]`, `Then the call raises "..."` | content refused; a wrong call |
| `Given <name> is installed where its alias leads` / `is not where its alias leads`, `Given <name> is installed in a folder an alias names`, `Given the script is [not] allowed <name>`, `When the script requires <name>` (through `@<name>`), `... through the alias`, `... by a relative path`, `... by its bare name`, `Then it gets the module`, `Then neoc refuses with a permission error naming <name>`, `Then neoc reports no library of that name where the alias leads`, `Then neoc reports the module is not found and says how to require it through an alias` | require |
| `Given the declarations in types/<name>.d.luau`, `When I list what require("<name>") exports` (the script requires `@<name>`), `Then every export is declared, a function as a function`, `Then every declaration is exported` | types |
| `When the neoc module kit benches <operation> against <reference>`, `Then <name> takes at most <ratio> times <reference>'s time` | performance (`@kit`) |

It runs the module's `features/` and its standard features, rendered for the module, in one run: `require.feature`,
`types.feature` and, with a bench report, `performance.feature` (one outline per `[[reference]]` over the operations
it gates, bounded by `max_ratio`). A module file of the same name is refused. The module's name, gate and references
come from `bench/kit.toml` (`SPEC_CONFIG` names another); a step that names another module fails. `tests/spec.rs`
keeps the module's own steps (`#[when]`/`#[then]` on `&mut neoc_module_spec::Spec`, its own state in
`world.state::<T>()`) and ends with:

```rust
fn main() {
    neoc_module_spec::run(env!("CARGO_MANIFEST_DIR"));
}
```

### One NeoC version

Each repository pins one NeoC version in three places, and the tools refuse a mismatch with the fix in the message:

| | a release (`0.3.0`) | edge (`develop`) |
|---|---|---|
| `neoc-module`, `neoc-module-spec` in Cargo.toml | `{ git = "https://github.com/flying-dice/neoc", tag = "v0.3.0" }` | `{ git = "https://github.com/flying-dice/neoc", rev = "<develop commit>" }` |
| kit image | `ghcr.io/flying-dice/neoc-module-kit:0.3.0` | `ghcr.io/flying-dice/neoc-module-kit:edge` |
| workflows | `uses: …@v0.3.0` with `neoc: 0.3.0` | `uses: …@develop` with `neoc: edge` |

- The kit (every command, and the workflows' first job, `neoc-kit doctor --strict`) reads Cargo.lock. Under a release kit,
  `neoc-module` and `neoc-module-spec` must be at that release's tag or its commit. Under edge, a `tag` pin is
  refused, and a `rev` other than the kit's commit is noted; the library's ABI check decides. `mlua` must be the ABI's
  version, one mlua-ir only (neoc-module's) and one cucumber only (neoc-module-spec's) may be locked, and `gungraun`
  must be the kit's gungraun-runner (0.20.1).
- After each build, `neoc module check` must accept the library: the ABI string is the image's neoc's.
- The workflows read which ref of themselves the run called (`referenced_workflows`, readable with `actions: read`)
  and refuse one that is not `v<neoc>` (or `develop` for edge). Without `actions: read` they warn and go on.
- macOS and the release use the release binaries of `v<neoc>`, which do not exist for edge: the CI's macOS jobs are
  skipped with a notice, and the release workflow refuses edge.

### The kit

```sh
kit="docker run --rm -v $PWD:/work -v neoc-kit-cache:/cache ghcr.io/flying-dice/neoc-module-kit:0.3.0"
$kit spec                    # build, check, bench, then the spec (fails on a spec failure or a bench gate)
$kit spec --coverage --no-bench   # the spec against an instrumented library: 100% of src/ lines or fail
$kit coverage-units          # the unit tests under cargo llvm-cov: 100% of src/ lines or fail
$kit lint                    # rustfmt's default style and clippy -D warnings, on every target
$kit bench                   # rotated paired timing against the OpenResty references -> bench/out/bench.md, .json
$kit units -- --save-baseline=before    # gungraun instruction counts; then -- --baseline=before
$kit profile decode --side neoc         # callgrind instructions per call, hottest functions; --perf: flamegraph
$kit doctor --strict         # the kit's NeoC, the module's pins and the DRY rules, as CI checks them; builds nothing
```

### CI

`.github/workflows/ci.yml`:

```yaml
name: CI
on:
  push:
    branches: [main]
  pull_request:
permissions:
  contents: read
  actions: read          # lets the workflow check its own ref against `neoc`
jobs:
  ci:
    uses: flying-dice/neoc/.github/workflows/native-module-ci.yml@v0.3.0
    with:
      neoc: 0.3.0
```

First `doctor --strict`: the pins and the [DRY rules](../../tooling/module-kit/README.md#dry-rules). Then on Linux
x86-64 (ubuntu-24.04) and arm64 (ubuntu-24.04-arm), in the kit image: `spec` (which benches),
`spec --coverage --no-bench`, `units`, `coverage-units` and `lint`. bench.md and both coverage reports go to the job summary,
and the kit's `bench/out` is uploaded as `bench-<name>-linux-<arch>`. On macOS arm64 (macos-15):
the release library is built, checked with the `v<neoc>` binary and put through the spec (`NEOC`,
`SPEC_LIBRARY`, no bench). Inputs:

| input | default | |
|---|---|---|
| `neoc` | required | `edge` or a NeoC release such as `0.3.0` (`v0.3.0` is accepted) |
| `config` | `bench/kit.toml` | the module's kit.toml: its name, crate path, library name, features and spec test |
| `spec-args` | `""` | extra arguments to `spec` on Linux, such as `--trials 12` |
| `units` | `true` | run the gungraun unit benches |
| `coverage` | `true` | hold both coverage gates |
| `macos` | `true` | run the spec on macOS (never for edge) |
| `kit-image` | `ghcr.io/flying-dice/neoc-module-kit` | the kit image repository, for a mirror; the tag is always `neoc` |

### Release

`.github/workflows/release.yml`:

```yaml
name: Release
on:
  push:
    tags: ["v*"]
  workflow_dispatch:
permissions:
  contents: read
jobs:
  release:
    permissions:
      contents: write    # attach to the release (on a tag only, but the grant is checked on every run)
      actions: read
    uses: flying-dice/neoc/.github/workflows/native-module-release.yml@v0.3.0
    with:
      neoc: 0.3.0
```

For each of `x86_64-unknown-linux-gnu` and `aarch64-unknown-linux-gnu` (on ubuntu-22.04 and ubuntu-22.04-arm, so
glibc 2.35 or later, like the neoc binaries) and `aarch64-apple-darwin` (macos-15; Intel Macs are not supported, [decision 039](../neoc/requirements/decisions/039-intel-macs-are-not-supported.md)): build the release library, name it `neoc-<name>.so|dylib`, check it with that target's `v<neoc>`
binary, and package `neoc-<name>-<version>-<target>.tar.gz` with the library, `types/<name>.d.luau` and a
`manifest.json` (`name`, `version`, `target`, `abi`, `neoc`, `library`, `types`), plus its `.sha256`. Each archive
is unpacked and its library loaded, refused without its grant, and put through the spec. On a tag, which must be
`v<version>` of the crate's Cargo.toml, the archives and checksums are attached to the repository's release, with one
`neoc-health-v1.json` that lists the packages and carries the CI snapshot of that commit (`ci`, null when the module's CI
has not published one: [the contract](../../tooling/module-kit/README.md#ci-metrics-and-the-release-health-json)).

| input | default | |
|---|---|---|
| `neoc` | required | a NeoC release such as `0.3.0`; edge is refused |
| `config` | `bench/kit.toml` | the module's kit.toml |
| `types` | `types/<name>.d.luau` | the declarations shipped in the archive |
| `spec` | `true` | run the spec against each unpacked library |
| `publish` | `true` | on a tag, attach the archives and checksums to its release (created if missing) |
| `kit-image` | `ghcr.io/flying-dice/neoc-module-kit` | the kit image repository (it checks Cargo.lock) |

## Versions

A module is built for one neoc: `neoc_module_abi` returns `neoc-module/<interface> luau/<release> mlua/<version>` and
neoc refuses a library whose string differs from its own: the error names both strings and says to rebuild against the matching `neoc-module` and pin `mlua` to this neoc's version. Rebuild against the matching `neoc-module`, with
the `mlua` pinned to the version in that string (`neoc_abi::MLUA`, which `neoc init` writes into `Cargo.toml`).
Linux and macOS only: mlua's module mode does not support Luau on Windows, so native modules are unsupported there. In module mode mlua does not support its
`send` and `async` features, so a module cannot hold a Lua value across threads. For a function that waits, use `neoc_module::wait`.

## Functions that wait

`neoc_module::wait::async_function` makes a Lua function from a future. It suspends the script thread that calls it, and the
other threads go on, as with neoc's own functions:

```rust
use neoc_module::wait::async_function;

exports.set("get", async_function(lua, |_, url: String| {
    Ok(async move { fetch(&url).await.map_err(mlua::Error::external) })
})?)?;
```

The closure reads the arguments. The future is `Send` and has Rust values only; what it gives becomes Lua values. neoc polls it
on the VM's thread and has no runtime to lend: a module that uses tokio's sockets or timers has its own `Runtime` and enters it.
A blocking library goes through that runtime's `spawn_blocking`. A script that stops waiting drops the future.

`wait::awaits` is for an object that is itself a future, which the script holds and waits for with a method; `wait::suspending` is
the part below both. All of them raise `this module needs a neoc whose
modules can wait` in a neoc without them ([design 010](../neoc/requirements/designs/010-native-modules-that-wait.md)).
