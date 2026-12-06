# neoc module kit

One Docker image per NeoC version with everything a native module repository needs to test, bench and profile its
module: OpenResty (the performance baseline), the `neoc` of that NeoC version, NeoC's Rust toolchain (with rustfmt and
clippy), the bench harness, valgrind (callgrind), perf, inferno, gungraun-runner, cargo-llvm-cov and the toolchain's
llvm-tools. The repository brings its module, a spec and a `bench/kit.toml`, and mounts itself at `/work`:

```sh
docker run --rm -v "$PWD:/work" -v neoc-kit-cache:/cache ghcr.io/flying-dice/neoc-module-kit:0.2.0 spec
```

How a module repository is laid out, pinned and wired into CI: [crates/neoc-module/README.md, "A module
repository"](../../crates/neoc-module/README.md#a-module-repository).

## Images

`ghcr.io/flying-dice/neoc-module-kit`, for linux/amd64 and linux/arm64, published by
[`.github/workflows/images.yml`](../../.github/workflows/images.yml) with the same tags as `ghcr.io/flying-dice/neoc`.
GHCR is the default and the name to pin. Docker Hub carries the same images and tags as `flyingdice/<image>`,
for GUIs and tools that only source from Docker Hub.

| tag | built from | its neoc |
|---|---|---|
| `0.2.0`, `0.2`, `latest` | the tag `v0.2.0` | the release `v0.2.0` (same commit, same ABI as its binaries) |
| `edge` | each push to `develop` | that commit of `develop` |

The image's neoc is compiled from the same checkout as the image, never another revision. Every command starts by
naming it:

```
neoc-module-kit 0.2.0: neoc 0.2.0 (3f2a…), module ABI neoc-module/1 luau/740 mlua/0.12.2, gungraun-runner 0.20.1
```

## Commands

The kit reads `bench/kit.toml` from `/work`. `--config PATH` (before the command) or `KIT_CONFIG` names another.
Reports go to `out/` beside kit.toml.

| command | what it does |
|---|---|
| `spec [--no-bench] [bench options]` | Builds the release library, checks it, benches it (unless `--no-bench`), then runs the module's spec, `cargo test --locked --test spec`, with `NEOC` (the image's neoc), `SPEC_LIBRARY` (the library, `neoc-<name>.so`), `SPEC_BENCH_REPORT` (bench.json; absent with `--no-bench`), `SPEC_CONFIG` (the kit.toml read) and `SPEC_MODULE` (the module's name). A spec built on [neoc-module-spec](../../crates/neoc-module/README.md#what-neoc-module-spec-gives-a-module) reads the module's name, gate and references from that kit.toml and runs its standard features (require, types, performance) with the module's own. Fails when the spec fails or the bench fails a gate. |
| `bench [--trials N] [--cpu N] [--memory SIZE] [--unconstrained]` | Times every operation in `bench.lua` under neoc and under OpenResty's LuaJIT for each reference: rotated paired trials, each run pinned to one CPU (`taskset`) with its data memory capped (`prlimit`, default 1g). Writes `bench.md` and `bench.json` (and appends bench.md to `GITHUB_STEP_SUMMARY` when set). Fails when a gated operation is slower than `max_ratio` times the reference, gives a different result, or raises; warns (a `WARN` result, and a GitHub annotation in Actions) when it is slower than the optional `warn_ratio` but within `max_ratio`. |
| `spec --coverage [--no-bench]` | The feature coverage gate: as `spec`, but the spec runs against a coverage-instrumented build of the library. Fails under 100% of the lines of the module's `src/`, listing the lines that did not run. See [Coverage gates](#coverage-gates). |
| `coverage-units [-- cargo llvm-cov args]` | The unit coverage gate: the module's Rust unit tests, `cargo llvm-cov --no-default-features --lib`, in-process with Luau embedded. Fails under 100% of the lines of `src/`, listing the lines that did not run. |
| `lint` | The module's style, the same in every module: `cargo fmt --check` in rustfmt's default style, and `cargo clippy -- -D warnings` on every target with Luau embedded (`--all-targets --no-default-features`) and on the shipped library (`--lib`). A module has no rustfmt, clippy or toolchain configuration of its own (the `shared-code` DRY rule). |
| `units [-- gungraun args]` | The module's gungraun unit benches, `cargo bench --no-default-features --bench units`: instructions per call with Luau embedded. `-- --save-baseline=NAME` and `-- --baseline=NAME` compare runs (baselines live in the cache volume). ASLR stays on (`GUNGRAUN_ALLOW_ASLR=yes`), since Docker's seccomp profile refuses `setarch`. |
| `profile OPERATION [--side neoc\|REFERENCE\|all] [--iterations N] [--perf] [--save-baseline NAME \| --baseline NAME]` | Callgrind instructions per call (N calls minus none, so start-up cancels out), the functions that cost most per call, an annotated listing, and with `--perf` a perf sample and an inferno flamegraph. Baselines go to `out/baselines/`. |
| `build` | Builds and checks the library, prints each side's environment. |
| `doctor [--strict]` | The kit's NeoC and the module's pins checked against it, then the [DRY rules](#dry-rules): broken ones are warnings, and with `--strict` a refusal (exit 2). Builds nothing; the reusable workflows run `doctor --strict` first. |
| `neoc ARGS...` | The image's neoc with the built module on `LUA_CPATH`. |
| `luajit ARGS...`, `resty ARGS...` | OpenResty with a reference loadable (`KIT_REFERENCE`, default the first). |
| `sh` | A shell in the image. |

Keep the cache volume (`-v neoc-kit-cache:/cache`): it holds cargo's registry and the build targets.

## One NeoC version, checked

A module repository pins one NeoC version in three places: this image's tag, its `neoc-module` and
`neoc-module-spec` dependencies and the reusable workflows' ref. mlua and mlua-ir come with `neoc-module` (re-exported
as `neoc_module::mlua` and `neoc_module::mlua_ir`; mlua-ir's macros find themselves through it), so they are not pinned
again. The kit refuses a module that does not match it before building anything, and a library its neoc would not load
after building it. Each refusal names the fix and exits 2:

- **neoc-module and neoc-module-spec.** Read from the module's `Cargo.lock`. A release image (`0.2.0`) requires each
  at `tag = "v0.2.0"` or at that tag's commit. An `edge` image refuses a `tag` pin (use that release's image), and
  notes, without failing, a `rev` other than its own commit: edge moves with every push, so the ABI check decides.
  `neoc-module` is required; `neoc-module-spec` is checked when locked. Either locked twice (two revisions) is
  refused.

  ```
  - neoc-module is pinned to NeoC tag v0.1.0 (commit …), but this kit is NeoC 0.2.0 (commit …). Pin one NeoC version
    everywhere: neoc-module = { git = "https://github.com/flying-dice/neoc", tag = "v0.2.0" } in Cargo.toml, then
    `cargo update -p neoc-module`; or run ghcr.io/flying-dice/neoc-module-kit:0.1.0 if you meant v0.1.0.
  ```

- **mlua.** The version locked must be the one in the image's ABI (`neoc module abi`).

  ```
  - mlua is locked at 0.12.1, but this kit's neoc loads modules built with mlua 0.12.2 (`neoc module abi`: …).
    mlua comes with neoc-module: pin neoc-module to this kit's NeoC (…), drop any mlua of your own, then
    `cargo update -p neoc-module`.
  ```

- **mlua-ir.** Only the one `neoc-module` brings, NeoC's own revision, may be locked: a second one means the module
  depends on mlua-ir itself, at another revision.

  ```
  - mlua-ir is locked 2 times (66fbbb7cdc23, c5ff8c72543c), but a module builds with the one neoc-module brings,
    NeoC's own: remove mlua-ir and mlua-ir-gen from Cargo.toml, use `neoc_module::mlua_ir` (its macros find
    themselves through neoc-module), then `cargo update -p neoc-module`.
  ```

- **cucumber.** With `neoc-module-spec` locked, only its cucumber may be: the spec's World is built with it, and a
  module's `#[when]`/`#[then]` must use the same one.

  ```
  - cucumber is locked at 0.22.1, 0.23.0, but the spec's World is neoc-module-spec's, built with cucumber 0.23.0:
    set cucumber = "0.23" in [dev-dependencies] and run `cargo update -p cucumber`.
  ```

- **Direct mlua, mlua-ir or mlua-ir-gen** (a note, not a refusal, when the revisions agree): neoc-module re-exports
  them, so the module can drop them and keep one pin.

- **The library.** After each build, `neoc module check neoc-<name>.so --name <name>` must accept it: it exports
  `neoc_module_abi` and `luaopen_<name>` and carries the image's ABI string.

  ```
  neoc-module-kit: this kit's neoc would not load …/neoc-hello_native.so:
    error: native module hello_native (…) was built for `neoc-module/1 luau/1 mlua/0.0.0`, but this neoc is
    `neoc-module/1 luau/740 mlua/0.12.2`. …
  This kit (…) loads `neoc-module/1 luau/740 mlua/0.12.2`. Build the module against the same NeoC: neoc-module = …
  ```

- **gungraun.** gungraun and gungraun-runner must be the same version. `units` requires `gungraun` in the lock at
  the image's gungraun-runner version (0.20.1); every other command checks it when it is locked.

  ```
  - gungraun is locked at 0.20.0, but this kit's gungraun-runner is 0.20.1; they must be the same version.
    Set gungraun = "=0.20.1" in [dev-dependencies] and run `cargo update -p gungraun`.
  ```

`coverage-units` checks the pins too (neoc-module, neoc-module-spec, mlua, mlua-ir, cucumber and, when locked, gungraun).

`bench.json` records the image under `kit` (image, neoc version, commit, ABI, gungraun-runner) and `bench.md` ends
with the same line the commands start with.

## DRY rules

Modules are many, and anyone may write one, so a module repository keeps only what is its own: its API, its code, its
stories and steps, its workloads and its README. Everything modules share comes from NeoC at the module's NeoC
version (the crates, the spec's standard features, the kit, the workflows) or, for the agent skills, from their own
repositories (the `skill` rule), and the template's files are all there. `doctor` checks this without building; `doctor --strict` fails on any finding, and NeoC's reusable CI
and release workflows run it first, so a module that copies what NeoC provides, or leaves out a template file, does not
pass CI. Each finding names its rule and the fix:

| rule | holds when |
|---|---|
| `one-pin` | Cargo.toml depends on no mlua, mlua-ir or mlua-ir-gen of its own, in any table: `neoc_module::{mlua, mlua_ir}` are NeoC's. |
| `neoc-crates` | `neoc-module` is in `[dependencies]` and `neoc-module-spec` in `[dev-dependencies]`, both from `https://github.com/flying-dice/neoc` by `tag` or `rev` (no path, branch or version), the same one; `[features]` is `default = ["module"]`, `module = ["neoc-module/module"]`. |
| `targets` | `[lib]` is named for the module with `crate-type = ["cdylib", "rlib"]`; `[[test]]` spec and `[[bench]]` units (or kit.toml's names) have `harness = false`. |
| `entry` | `src/` calls `neoc_module::module!(<name>, <api>)` once and writes none of what it writes: no `#[mlua::lua_module]`, `luaopen_`, `abi!()`, `neoc_module_abi`, `schema()`, `__mlua_ir_install`, nor the declarations or doc-example tests (`module!` adds both to `cargo test --lib`). |
| `shared-code` | No `rustfmt.toml`, `clippy.toml` or `rust-toolchain` of its own (the kit's toolchain and default style are every module's). Nothing NeoC provides is copied: no `"neoc.array_metatable"` literal or `MAX_DEPTH` constant of its own (`neoc_module::ARRAY_METATABLE`, `push_array_metatable`, `MAX_DEPTH`); in `tests/`, no cucumber World of its own and no direct read of `SPEC_LIBRARY`, `SPEC_BENCH_REPORT`, `SPEC_CONFIG` or `SPEC_MODULE` (`neoc_module_spec`); no `harness.lua` beside the bench script (the kit puts it there). |
| `standard-features` | `features/` has no `require.feature`, `types.feature` or `performance.feature`, and no feature uses their steps: neoc-module-spec runs them for every module. |
| `layout` | The crate is the repository root, with `Cargo.lock`, `.cargo/config.toml` (the macOS link setting), `README.md`, at least one `features/*.feature`, `tests/spec.rs` ending in `neoc_module_spec::run(...)`, `benches/units.rs`, the bench script, `types/<name>.d.luau` as mlua-ir-gen writes it (`-- GENERATED by mlua-ir-gen`), and a `.gitignore` that ignores `target/` and kit.toml's `out/`. |
| `licence` | Cargo.toml has a `license`, and each licence it names has its `LICENSE-<ID>` file (`MIT OR Apache-2.0`, as NeoC: `LICENSE-MIT`, `LICENSE-APACHE`). |
| `workflows` | `.github/workflows/` holds `ci.yml` and `release.yml` only. Every ci.yml job is `uses: flying-dice/neoc/.github/workflows/native-module-ci.yml@<ref>` with `neoc:` at this kit's NeoC (`@develop` with `neoc: edge` for an edge kit, `@vX.Y.Z` with `neoc: X.Y.Z` for a release kit), turns off none of `coverage`, `units` and `macos`, passes no `--no-bench`, and runs on `pull_request`. Every release.yml job is `native-module-release.yml@vX.Y.Z` with `neoc: X.Y.Z` (a release kit's own; an edge kit accepts the release the module will move to) and keeps `spec`. |
| `skill` | Both agent skills are submodules with a Claude Code link: `.agents/skills/neoc-module-dev` from `https://github.com/flying-dice/neoc-module-dev-skill` (what is module-specific) and `.agents/skills/fd-build` from `https://github.com/flying-dice/fd-build-skill` (building in general, starting with the Gherkin features written from the user stories), each with `.claude/skills/<name>` a symlink to `../../.agents/skills/<name>`. |
| `performance` | kit.toml's `[bench]` has `max_ratio` at most 1.5 and `warn_ratio` at most 1.1 (and not over `max_ratio`), and some `[[reference]]` gates an operation: every module is measured against a reference people use, fails over 1.5x its time and warns over 1.1x. |

```
neoc-module-kit: 3 DRY rule finding(s) (tooling/module-kit/README.md, "DRY rules"):
  - [one-pin] Cargo.toml [dependencies] depends on mlua itself; neoc-module brings it at NeoC's version (neoc_module::mlua): remove it
  - [entry] src/lib.rs has `#[mlua::lua_module]`: neoc_module::module!(<name>, <api>) writes it
  - [standard-features] features/require.feature is a standard feature, which neoc-module-spec runs for every module: delete the copy
```

What a module does that every module would want belongs in NeoC (a step in neoc-module-spec, a helper in
neoc-module, an input of the workflows), not in the repository. The template,
[`neoc-module-template`](https://github.com/flying-dice/neoc-module-template), holds every rule, as does
[`neoc-vnd-simd-json`](https://github.com/flying-dice/neoc-vnd-simd-json), the reference module made from it; the
coverage gates and `neoc module check` decide the rest.

## Coverage gates

Two gates, each 100% of the lines of the module's own `src/`, measured two ways; the reusable CI workflow holds both
on Linux. Neither counts dependencies, the toolchain or unit tests kept beside the code as `src/<file>_tests.rs`
(llvm-cov's `-ignore-filename-regex '(registry|rustc)/|_tests\.rs$'`). Lines are gated; regions are reported
alongside, not gated: a `?` after a mlua or Luau call that fails only when memory runs out never takes its error path.

- **Feature coverage, black box: `spec --coverage`.** The kit builds the release library a second time, with only
  the module's own crate compiled with `-C instrument-coverage` (`cargo rustc --release --lib -- -C
  instrument-coverage`, default features on, its own target folder; dependencies and the spec's test binary are not
  instrumented). It checks it with `neoc module check`, then runs the spec exactly as `spec` does, with the image's
  neoc, `SPEC_LIBRARY` naming the instrumented library and `LLVM_PROFILE_FILE=/tmp/neoc-kit-coverage/%p-%m.profraw`.
  Each neoc process that loads the library writes a profile as it exits, from the profiler runtime linked into the
  library. The kit merges them with `llvm-profdata` and reports with `llvm-cov` against the library:
  `out/coverage-features.txt` (and `.json`, llvm-cov's summary). With `--no-bench`, as CI runs it after `spec` has
  benched, the bench is skipped; without it, the bench times the uninstrumented library and the spec's `@kit`
  scenarios read that report.
- **Unit coverage, white box: `coverage-units`.** The module's Rust unit tests, run in-process by `cargo llvm-cov
  --no-default-features --lib` (the default `module` feature off, so mlua embeds Luau, as for the unit benches):
  `out/coverage-units.txt` (and `.json`). It checks the pins first.

The figures are llvm-cov's own (what `cargo llvm-cov --fail-under-lines 100` gates). It misses a line when any
instantiation of a generic function misses it, so the lines that did not run are listed from the view with
instantiations, each with its source:

```
feature coverage (47 neoc processes): 222/239 lines of src/ ran (92.89%), regions 318/354 (not gated): FAIL: under 100% of lines
  src/decode.rs: 85/95 lines (89.5%), 114/127 regions
  …
Lines that did not run:
  src/decode.rs:56: return Err("out of Lua stack space".into());
  src/decode.rs:114: fn visit_none<E: de::Error>(self) -> Result<(), E> {
```

Writing a module for both gates:

- Keep unit tests in `src/<file>_tests.rs`, included as `#[cfg(all(test, not(feature = "module")))]
  #[path = "<file>_tests.rs"] mod tests;`.
- Gate the entry point on the module feature, so the unit tests call the plain function with an embedded Luau:
  `neoc_module::module!(<name>, <api>)` does (`luaopen_<name>` and `neoc_module_abi` only with the `module` feature,
  its declarations and doc-example tests only without it).
- A macro's code counts on the macro's line. `neoc_module::module!` and `neoc_module::abi!()` run when neoc loads the
  library (feature coverage); in the unit tests `module!`'s line runs through `<name>(lua)` and `schema()`.
- What NeoC's crates hold (neoc-module's serde bridge, `mlua_ir::Null`, the spec crate) is NeoC's to cover, not the
  module's: neither gate counts it.

The [example module](example), written that way, reaches 100% on both.

## kit.toml

Paths are relative to kit.toml.

```toml
[module]
name = "simd_json"     # the require and grant name; the library ships as neoc-<name>.so
path = ".."            # its cargo project (default ".")
# lib = "simd_json"    # the [lib] name, if not `name`
# features = []        # cargo features for the release library

[bench]
script = "bench.lua"   # default
trials = 8             # default 8
max_ratio = 1.5        # the gate: fail over this neoc time / reference time (default 1.0)
warn_ratio = 1.1       # optional: pass with a warning over this (a GitHub annotation in CI)
# allow = []           # grants bench.lua needs besides the module and std:time
# units = "units"      # the gungraun bench target (default units)

# [spec]
# test = "spec"        # the cargo test target `spec` runs (default spec)

[[reference]]
name = "openresty-cjson"
kind = "openresty"     # a library OpenResty ships, loaded as is; nothing is fetched or built
# gate = ["decode"]    # the operations this reference gates (default all; [] gates none)

# [[reference]]
# name = "lua-toml"
# kind = "lua"         # plain Lua sources at a pinned git revision, as published
# git = "https://github.com/…"
# rev = "<commit>"     # or path = "../vendor/…"
# lua_path = ["?.lua", "?/init.lua"]
```

`bench.lua` lists the operations with the [harness](harness.lua), which runs unchanged under neoc (Luau) and LuaJIT:
`harness.run({ { name = "decode", fn = json.decode, input = text, check = optional } })`. A `nil` fn means that
side has no such operation (reported, not gated). `check` turns a result into what both sides must agree on.

## Build and test the kit

```sh
docker build -f tooling/module-kit/Dockerfile --build-arg REVISION="$(git rev-parse HEAD)" -t neoc-module-kit:dev .
REVISION="$(git rev-parse HEAD)" tooling/module-kit/smoke.sh neoc-module-kit:dev
```

The build context is the repository root, filtered by [`Dockerfile.dockerignore`](Dockerfile.dockerignore) (the root
`.dockerignore` leaves the kit out of the neoc and neocloud images). [`smoke.sh`](smoke.sh), which images.yml runs on
both architectures for every build, checks the image's neoc against this checkout's ABI and commit, runs `doctor` and
`spec` on the [example module](example) (one function benched against OpenResty's cjson, ungated), holds both
coverage gates on it, checks that both fail on a copy with a line nothing runs and name that line (which shows that a
neoc process wrote the instrumented library's profile), checks that the kit refuses a library built for another
ABI, and runs `doctor --strict` twice: on the example, which is written as a module repository is, it must find
nothing but the rules the example cannot meet inside NeoC's tree (one crate at the repository root, the NeoC crates by
git pin, the workflows, the skills, the licence files) and the ungated bench; on a plain mlua module (the neoc-module test
fixture) it must refuse, naming the `one-pin` and `entry` rules.
