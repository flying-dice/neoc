# neoc module kit

One Docker image per NeoC version with everything a native module repository needs to test, bench and profile its
module: OpenResty (a reference neoc modules may still use; neoc's own performance baseline is Lute, run from the
`LUTE` binary you give it), the `neoc` of that NeoC version, NeoC's Rust toolchain (with rustfmt and
clippy), the bench harness, valgrind (callgrind), perf, inferno, gungraun-runner, cargo-llvm-cov and the toolchain's
llvm-tools. The repository brings its module, a spec and a `bench/kit.toml`, and mounts itself at `/work`:

```sh
docker run --rm -v "$PWD:/work" -v neoc-kit-cache:/cache ghcr.io/flying-dice/neoc-module-kit:0.3.0 spec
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
| `0.3.0`, `0.3`, `latest` | the tag `v0.3.0` | the release `v0.3.0` (same commit, same ABI as its binaries) |
| `edge` | each push to `develop` | that commit of `develop` |

The image's neoc is compiled from the same checkout as the image, never another revision. Every command starts by
naming it:

```
neoc-module-kit 0.3.0: neoc 0.3.0 (3f2a…), module ABI neoc-module/1 luau/740 mlua/0.12.2, gungraun-runner 0.20.1
```

## Commands

The kit reads `bench/kit.toml` from `/work`. `--config PATH` (before the command) or `KIT_CONFIG` names another.
Reports go to `out/` beside kit.toml.

| command | what it does |
|---|---|
| `spec [--no-bench] [bench options]` | Builds the release library, checks it, benches it (unless `--no-bench`), then runs the module's spec, `cargo test --locked --test spec`, with `NEOC` (the image's neoc), `SPEC_LIBRARY` (the library, `neoc-<name>.so`), `SPEC_BENCH_REPORT` (bench.json; absent with `--no-bench`), `SPEC_CONFIG` (the kit.toml read) and `SPEC_MODULE` (the module's name). A spec built on [neoc-module-spec](../../crates/neoc-module/README.md#what-neoc-module-spec-gives-a-module) reads the module's name, gate and references from that kit.toml and runs its standard features (require, types, performance) with the module's own. Fails when the spec fails or the bench fails a gate. |
| `bench [--trials N] [--cpu N] [--memory SIZE] [--unconstrained]` | Times every operation in `bench.lua` under neoc and, for each reference, under Lute (`kind = "lute"`, recommended for neoc modules: that reference's own Luau script, on the pinned Lute) or OpenResty's LuaJIT: rotated paired trials, each run pinned to one CPU (`taskset`) with its data memory capped (`prlimit`, default 1g). Writes `bench.md` and `bench.json` (and appends bench.md to `GITHUB_STEP_SUMMARY` when set). Fails when a gated operation is slower than `max_ratio` times the reference, gives a different result, or raises; warns (a `WARN` result, and a GitHub annotation in Actions) when it is slower than the optional `warn_ratio` but within `max_ratio`. |
| `spec --coverage [--no-bench]` | The feature coverage gate: as `spec`, but the spec runs against a coverage-instrumented build of the library. Fails under 100% of the lines of the module's `src/`, listing the lines that did not run. See [Coverage gates](#coverage-gates). |
| `coverage-units [-- cargo llvm-cov args]` | The unit coverage gate: the module's Rust unit tests, `cargo llvm-cov --no-default-features --lib`, in-process with Luau embedded. Fails under 100% of the lines of `src/`, listing the lines that did not run. |
| `lint` | The module's style, the same in every module: `cargo fmt --check` in rustfmt's default style, and `cargo clippy -- -D warnings` on every target with Luau embedded (`--all-targets --no-default-features`) and on the shipped library (`--lib`). A module has no rustfmt, clippy or toolchain configuration of its own (the `shared-code` DRY rule). |
| `units [-- gungraun args]` | The module's gungraun unit benches, `cargo bench --no-default-features --bench units`: instructions per call with Luau embedded. `-- --save-baseline=NAME` and `-- --baseline=NAME` compare runs (baselines live in the cache volume). ASLR stays on (`GUNGRAUN_ALLOW_ASLR=yes`), since Docker's seccomp profile refuses `setarch`. |
| `profile OPERATION [--side neoc\|REFERENCE\|all] [--iterations N] [--perf] [--save-baseline NAME \| --baseline NAME]` | Callgrind instructions per call (N calls minus none, so start-up cancels out), the functions that cost most per call, an annotated listing, and with `--perf` a perf sample and an inferno flamegraph. Baselines go to `out/baselines/`. |
| `build` | Builds and checks the library, prints each side's environment. |
| `doctor [--strict]` | First the module's [names](#reserved-names) (a reserved name, or an `@` in a grant, is always a refusal, exit 2), then the kit's NeoC and the module's pins checked against it, then the [DRY rules](#dry-rules): broken ones are warnings, and with `--strict` a refusal (exit 2). Builds nothing; the reusable workflows run `doctor --strict` first. |
| `neoc ARGS...` | The image's neoc, after building the module. A script requires the module through an alias to the built library, `bench/out/lib/module/lib<name>` (the kit logs the path): neoc finds a native library only through an alias or a path. The bench and the spec give the alias `@<name>` themselves. |
| `lute ARGS...` | The pinned Lute (`LUTE`, or `lute` in kit.toml), to try a reference script. |
| `luajit ARGS...`, `resty ARGS...` | OpenResty with a reference loadable (`KIT_REFERENCE`, default the first). |
| `sh` | A shell in the image. |

Keep the cache volume (`-v neoc-kit-cache:/cache`): it holds cargo's registry and the build targets.

## One NeoC version, checked

How the kit knows what to tell you to pin: the image's version (`NEOC_KIT_VERSION`, the tag it was built from) says
whether it is a release, and the neoc it carries (`neoc --version`) says its commit. A release image (`0.3.0`, or a
prerelease such as `0.3.0-rc.1`) always offers the published tag, `neoc-module = { git = "https://github.com/flying-dice/neoc",
tag = "v0.3.0" }`, never a commit. A development image (`edge`, `pr-N`, `dev`) offers its commit as `rev`, and says the
commit must be pushed to that repository first or a fresh checkout cannot fetch it. `neoc init` makes the same choice
when it scaffolds a module: the release tag its release workflow stamps (`NEOC_RELEASE_TAG`) else its commit, with the
same note.

A module repository pins one NeoC version in three places: this image's tag, its `neoc-module` and
`neoc-module-spec` dependencies and the reusable workflows' ref. mlua and mlua-ir come with `neoc-module` (re-exported
as `neoc_module::mlua` and `neoc_module::mlua_ir`; mlua-ir's macros find themselves through it), so they are not pinned
again. The kit refuses a module that does not match it before building anything, and a library its neoc would not load
after building it. Each refusal names the fix and exits 2:

- **neoc-module and neoc-module-spec.** Read from the module's `Cargo.lock`. A release image (`0.3.0`) requires each
  at `tag = "v0.3.0"` or at that tag's commit. An `edge` image refuses a `tag` pin (use that release's image), and
  notes, without failing, a `rev` other than its own commit: edge moves with every push, so the ABI check decides.
  `neoc-module` is required; `neoc-module-spec` is checked when locked. Either locked twice (two revisions) is
  refused.

  ```
  - neoc-module is pinned to NeoC tag v0.1.0 (commit …), but this kit is NeoC 0.3.0 (commit …). Pin one NeoC version
    everywhere: neoc-module = { git = "https://github.com/flying-dice/neoc", tag = "v0.3.0" } in Cargo.toml, then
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

## Reserved names

`doctor` refuses, before anything else and with or without `--strict`, a module that takes a name neoc and Lute own, or
that grants a name neoc does not have ([decision 033](../../crates/neoc/requirements/decisions/033-native-modules-are-required-through-luau-aliases.md)):

- **A module or alias in a reserved namespace**: `@neoc`, `@lute`, `@std` and `@batteries`. The names it reads are
  kit.toml's `[module] name`, `lib` (the library's name, which a grant also uses) and `alias` (the alias the project
  requires it by, when it is not the name), and the aliases declared by the `.luaurc` and the `.config.luau` in kit.toml's
  folder, the module's project folder and the repository root. A name is reserved the way neoc's resolver reserves it,
  in any case and with or without its `@` and path (`std`, `@std`, `@std/json`, `STD`; not `stdlib`). A name with a
  leading `@` is refused too: a module is named for its library, and the alias that reaches it belongs to the project.
- **A file doctor cannot read is never called clean.** A `.luaurc` is JSON that Luau lets carry comments (`//` and
  `/* */`), trailing commas and a byte order mark; one that still does not parse (trailing junk, an unterminated string)
  is refused, naming the parse error. The kit never runs project code, so a `.config.luau` is read, not run, in its
  documented form with literals only: `return { luau = { aliases = { name = "./path", ["other-name"] = "./other" } } }`
  (comments, `;` or `,` between fields, quoted and long strings). One written any other way (a `local`, a call, a
  computed value) is refused with a request to write the literal table.
- **A grant that starts with `@`** (`[bench] allow`) must be a built-in module of neoc. A built-in module is granted by
  its own name (`--allow @lute/fs`, decisions 030 and 031), and the kit does not keep a list of them: it asks the neoc
  it carries, by requiring the name with nothing allowed in an empty folder (neoc refuses a built-in for want of a
  grant: `@lute/*` today, `@neoc/*` after M5). Any other `@` grant is refused: a third-party module is granted by its
  library name, never by an alias (`simd_json`, not `@simd_json`), and `@std` and `@batteries` modules, which are
  Lute's own library, take no grant of their own: grant the `@lute/*` modules they use.

```
neoc-module-kit: 2 name(s) refused (decision 033; tooling/module-kit/README.md, "Reserved names"):
  - [names] kit.toml [module] name is 'std', in the reserved namespace @std (@neoc, @lute, @std, @batteries are neoc's and Lute's own; a third-party module never takes one): choose a name of your own (for example acme_std): the name its require, library (neoc-<name>.so) and grant share
  - [names] kit.toml [bench] allow has '@simd_json', which is no built-in module of neoc: a third-party module is granted by its library name, never an alias (decision 033: as `simd_json`, not `@simd_json`), and a built-in module by its own name (`@lute/fs`): use 'simd_json'
```

The reserved names are neoc's own, so `test_neoc_kit.luau` ties them to it: it reads the namespaces neoc's resolver mounts
(`neoc_vm_lute::MOUNTS`, `neoc_vm_core::lute::ALIAS` and `neoc_vm_core::modules::ALIAS`, which the resolver
matches without regard to case) from neoc's sources, runs neoc to show that a project alias in each of them, in any
case, loses to the built-in while other names (`stdlib`, `lutes`) win, and asks it which grants are built-in modules
(`@neoc/fs`, `@lute/process`).

## CI metrics and the release health JSON

Two things carry a module's health, both plain JSON; the workflows publish no dashboard image and make no separate metrics release.

**Run history (CI).** Opt in to the shared native-module CI publisher with `publish-metrics: true` and grant the caller `contents: write` and `actions: read`. The validation jobs ask for `contents: read` only, and the `pins` and publisher jobs ask for nothing and inherit the caller's permissions, so a caller that does not opt in needs nothing new (a caller without `actions: read` still skips the workflow-ref check with a warning, as before). Do not grant a write token to a pull request workflow from a fork. Metrics are collected, uploaded and published only for main-branch pushes or manual main runs; a caller that opts in but lacks a permission loses only the publisher, visibly.

```yaml
permissions:
  contents: write
  actions: read
jobs:
  ci:
    uses: flying-dice/neoc/.github/workflows/native-module-ci.yml@develop
    with:
      neoc: edge
      publish-metrics: true
```

Use the matching released workflow and NeoC version for release-pinned modules. Each main run adds its record to `history.json` on the caller's `metrics` branch (the last 100 runs; `latest.json` is the newest) and uploads its own record as the **`native-module-metrics`** workflow artifact (`native-module-metrics.json`, kept per run, replaced by a rerun's current attempt). The record is `{run_id, run_number, attempt, commit, status, date, runtime, jobs, platforms}`: the verdict over the validation jobs, their results, and per architecture the feature and unit line coverage, the median timings by operation and the workload fingerprint. The artifact is that run's own record, taken from the history the branch holds even when a newer run's is the branch's latest; a failure producing it never changes the validation result.

The publisher reads the run's jobs of every attempt, so that a rerun of some jobs (or of the publisher alone) keeps the results and reports of the jobs it did not repeat, and a rerun job that lost its report shows unavailable rather than an older execution's. GitHub also lists copies of the jobs a rerun did not repeat under the new attempt, with the original execution's timestamps; the publisher credits each execution to the earliest attempt that lists it, so a copy never names an artifact that was not uploaded. Its inputs come from the most recent executed attempt of each validation job within the same run: it selects this run's and this commit's `metrics-<arch>-<attempt>` artifact of each architecture's newest kit job by id (the metrics artifacts are kept for 30 days, matching how long GitHub allows a rerun; a repository or organisation retention policy may end their availability earlier, and the architecture then shows unavailable), accepts one only if it holds nothing but the four report files within size limits and rebuilds it from validated numbers (anything else makes that architecture unavailable, never partial), runs the pinned [neoc-ci-metrics](https://github.com/flying-dice/neoc-ci-metrics) Luau application in a NeoC binary pinned by SHA-256 under a scrubbed environment with no token, and updates the `metrics` branch using non-force pushes with retries. The pinned collector writes only JSON (`history.json` and `latest.json`), so the README SVG is deprecated; a branch published by an earlier version keeps its old SVGs (and they remain in Git history), which are no longer updated and need not be removed. It never checks out or runs the module's code. Missing measurements remain unavailable; a failed publisher, or a failure collecting or uploading the reports, is visible but never changes the validation result. Reruns replace earlier attempts, and older runs cannot replace a newer snapshot. The metrics branch's Git history is not pruned.

**Release health JSON.** `native-module-release.yml`, on a tag, attaches to the tag's release the module's archives and checksums (`neoc-<name>-<version>-<target>.tar.gz` and `.sha256`, one pair per target of the workflow's `pins` matrix) and one **`neoc-health-v1.json`**. Its `publish` job writes the JSON only after every package job has passed and the downloaded assets are exactly those pairs, each checksum naming its archive with the archive's digest and each manifest naming this module, version, target and NeoC; otherwise the release is refused and nothing is attached. The JSON is the whole contract:

```json
{
  "schema": 1,
  "repository": "owner/repo",
  "version": "v0.3.3",
  "commit": "<40 hex>",
  "release_run_id": 12345678901,
  "release_run_attempt": 1,
  "neoc": "0.3.3",
  "abi": "neoc-module/1 luau/740 mlua/0.12.2",
  "spec": true,
  "packages": [
    { "target": "x86_64-unknown-linux-gnu", "archive": "neoc-<name>-0.3.3-x86_64-unknown-linux-gnu.tar.gz", "checksum": "neoc-<name>-0.3.3-x86_64-unknown-linux-gnu.tar.gz.sha256" }
  ],
  "ci": null
}
```

`ci` is the run history's record (above) for the release's exact commit, or `null`. The publish job reads `history.json` of the `metrics` branch through the contents API with the repository's own token (the `contents` right it already holds for the release; no checkout, no caller code), keeps the records whose 40-character `commit` equals the release commit, takes the newest by run number then attempt and rebuilds it from validated values. With no `publish-metrics` history, no record of that commit yet (the release can run before main's CI has published), an unreadable history or an invalid record, `ci` is `null`: the packages and the release are produced as before, and the JSON is still attached. `neoc` is the NeoC release whose binaries checked every library, `abi` the module ABI they report (every archive must agree or the release is refused) and `spec` whether the module's spec ran against each unpacked library. A release is written once: an existing release's published archives and checksums are never replaced. A rerun leaves a complete release as it is when every asset is uploaded and its `neoc-health-v1.json` is the trusted contract (uploaded, `application/json`, small, parsing, and equal on `schema`, `repository`, `version`, `commit`, `neoc`, `abi` and `packages`; the release run id and attempt may differ), without comparing rebuilt archive bytes. When assets are missing it uploads only those, and only when the ones present are byte-identical to the verified build; an invalid existing health asset or a differing binary fails the run. Package jobs build with the Rust toolchain pinned by the released NeoC (its `rust-toolchain.toml`, installed with `rustup` before any `cargo`), not the runner image's. Check a release's health by downloading `neoc-health-v1.json` and the archives it lists, and verifying each checksum.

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

## Lute references

For a neoc module, the reference is Lute: a Luau script that does the same work as the module's operation through
Lute's own library (`@std/*`, `@batteries/*`, `@lute/*`), run on the pinned Lute release binary. `kit bench` times the
module under neoc against that script under Lute, with the same gates as any reference (a gated operation over
`max_ratio` fails, over `warn_ratio` warns, a different result fails). OpenResty references (`kind = "openresty"`)
and plain Lua sources (`kind = "lua"`) keep working beside it, for a module whose job OpenResty does.

```toml
[[reference]]
name = "lute-std-json"
kind = "lute"
gate = ["encode_ints"]          # the operations this reference gates (default all)
# script = "bench.lute.luau"    # the Luau script run on Lute, relative to kit.toml (default: the bench script's name
                                # with .lute.luau)
# lute = "../tools/lute"        # the binary, when LUTE is not set (relative to kit.toml)
```

- **The binary.** The kit never fetches or builds Lute and never looks on `PATH`, where another release (or the
  unoptimised published arm64 binary) could hide. Name the pinned release binary with `LUTE=/path/to/lute` in the
  environment, or `lute = "path"` in the reference or `[bench]`; `LUTE` wins. It must be executable and report
  `lute --version` Lute 1.0.0 (`KIT_LUTE_VERSION` names another pin). Otherwise `bench`, `profile`, `build` and `lute`
  stop, before the module is built, saying which of these is missing. `bench.md` and `bench.json` record the Lute
  version (`environment.lute`).
- **Not on arm64.** Lute v1.0.0's arm64 release job loses the `Release` build type, so its published linux-aarch64 and
  macos-aarch64 binaries run plain Luau 4-5x slower than a release build, and neoc would look fast against them
  ([the issue](../../.issues/lute/the-arm64-release-binary-is-unoptimised.md)). The kit refuses those two binaries for
  benchmarking, by their SHA-256 (v1.0.0's only: a new pin needs its published arm64 digests added to `LUTE_UNOPTIMISED`
  in `neoc-kit`), and names the remedy: a release build of Lute v1.0.0 (`crates/neoc/benchmarks/lute/Dockerfile` builds
  one) or Lute built from its tag as a release, or running on linux/x86_64, where the published binary is optimised.
  `kit lute`, which only runs a script, takes any pinned Lute.
- **Where no optimised Lute exists**, set `KIT_LUTE_NOT_MEASURED=<the reason>` (the reusable CI does on linux/arm64).
  Every `lute` reference is then not run: `bench.md` opens with `NOT MEASURED: <reference>` and the reason, each of its
  rows says `NOT MEASURED`, `bench.json` has `not_measured` and `measured: false` with no ratio, and the run warns (a
  GitHub annotation in Actions). It does not fail, and it never reads as a pass. The module's performance scenarios
  (`@kit`) are not run for a reference with no ratio, which the run says.
- **The script.** It sits beside `bench.lua`, in the folder `[bench] script` names (`cases/bench.lua` gives
  `cases/bench.lute.luau`), and runs from there with the [harness](harness.lua), which the kit
  puts beside every bench and reference script: `local harness = require("./harness")` and `harness.run({ { name =
  "encode_ints", fn = ..., input = ..., check = ... } }, process.args)`, with `local process = require("@lute/process")`
  and the same operation names as `bench.lua`. Lute hands a script its arguments only through `@lute/process`, so the
  script passes them. Use Lute's library for the work; what a Lute operation returns is compared with the module's
  through `check`, so give both a `check` that turns the result into the same value (the
  [example](example/bench/bench.lute.luau) strips whitespace, since `@std/json` writes `, ` between items).
- **What a reference may do at an operation.** Offer it, and it is gated as `gate` says. Not offer it (the script
  lists it with a `nil` `fn`, or leaves it out): it is reported `n/a: not provided`, is not gated for that reference
  (`gated: false` in `bench.json`), and the bench does not fail. Offer it and raise: a gated operation fails
  (`FAIL: raised ...`), an ungated one is reported `not gated: raised ...`.
- **A side must finish.** When `harness.run` has run every requested operation it prints its completion record, the
  exact line `neoc-kit-harness: done <nonce>`. The kit makes up the nonce for each run of each side and passes it to the
  script as a last argument, `nonce=<nonce>`, which the harness echoes back (the Lute script's `process.args` carries it
  too), so nothing a script prints can pass for the record: a bare `done`, the record without the nonce, or one with
  another nonce is only output. Every side (neoc, LuaJIT, Lute) must print its record, or the bench fails naming the
  side. The kit reads a side's measurements from the lines before the record; a plain `done` printed earlier (say, while
  a reference prepares a fixture) is ignored, and so is output after the record, such as a cleanup message. A script with
  nothing to run, such as a reference that omits every unsupported operation, passes `{}` and still prints the record.
  The neoc side may not run nothing: the operations measured come from it, so a neoc `bench.lua` that times no operation
  (none given, or every one unsupported or raising) fails the bench; the reports are still written, `bench.md` says
  nothing was measured, and `spec` still runs the module's functional spec, without the performance scenarios, before it
  fails. A Lute side must also write nothing to stderr; a neoc or LuaJIT side may warn there. An exit status cannot say
  a side finished: Lute v1.0.0 exits 0 after an uncaught error that follows a wait
  ([`.issues/lute/an-uncaught-error-after-a-wait-exits-0.md`](../../.issues/lute/an-uncaught-error-after-a-wait-exits-0.md)),
  printing its trace to stderr, which would otherwise leave no rows and read as `n/a: not provided`. "Not provided" is
  only for an operation the script lists with a `nil` `fn` or leaves out, from a side that still finishes.
- **The run.** `lute run <script> runtime=lute key=value...`, pinned to one CPU with its data memory capped like every
  side, in rotated trials. Every side is told its runtime (`runtime=neoc`, `runtime=lute`, `runtime=luajit`): the
  harness never guesses it from what the runtime has loaded, which neoc with `@lute/process` granted would fool.
  `kit profile OPERATION --side <reference name>` counts its instructions under callgrind as it does for any reference.
  Under neoc a script that requires the harness by path (`./harness`) passes `_NEOC_ARGS` to `harness.run`; `bench.lua`
  requires it by name (`require("harness")`), as the example does.

Try the example: `LUTE=/path/to/lute` and `--config tooling/module-kit/example/bench/kit-lute.toml bench`.

## kit.toml

Paths are relative to kit.toml.

```toml
[module]
name = "simd_json"     # the require and grant name; the library ships as neoc-<name>.so (never @neoc, @lute, @std or @batteries)
path = ".."            # its cargo project (default ".")
# lib = "simd_json"    # the [lib] name, if not `name`
# alias = "simd_json"  # the alias the project requires it by, if not `name` (doctor checks it is not reserved)
# features = []        # cargo features for the release library

[bench]
script = "bench.lua"   # default
trials = 8             # default 8
max_ratio = 1.5        # the gate: fail over this neoc time / reference time (default 1.0)
warn_ratio = 1.1       # optional: pass with a warning over this (a GitHub annotation in CI)
# allow = []           # grants bench.lua needs besides the module and @neoc/time (library names, never an @alias)
# lute = "../tools/lute"   # the Lute binary of `lute` references, when LUTE is not set
# units = "units"      # the gungraun bench target (default units)

# [spec]
# test = "spec"        # the cargo test target `spec` runs (default spec)

[[reference]]
name = "lute-std-json"
kind = "lute"          # a Luau script on the pinned Lute (recommended for a neoc module; a reference with no kind is `openresty`): see Lute references
# script = "bench.lute.luau"
# gate = ["decode"]    # the operations this reference gates (default all; [] gates none)

# [[reference]]
# name = "openresty-cjson"
# kind = "openresty"   # a library OpenResty ships, loaded as is; nothing is fetched or built

# [[reference]]
# name = "lua-toml"
# kind = "lua"         # plain Lua sources at a pinned git revision, as published
# git = "https://github.com/…"
# rev = "<commit>"     # or path = "../vendor/…"
# lua_path = ["?.lua", "?/init.lua"]
```

`bench.lua` lists the operations with the [harness](harness.lua), which runs unchanged under neoc (Luau), Lute (Luau)
and LuaJIT: `harness.run({ { name = "decode", fn = json.decode, input = text, check = optional } })`. A `nil` fn means
that side has no such operation (reported, not gated). Under neoc, `bench.lua` requires the module through its alias,
`require("@<name>")`, which the kit points at the built library (a `.luaurc` above the run folder; one in the bench
folder wins). `check` turns a result into what both sides must agree on.
A `lute` reference lists its operations the same way in its own script.

## Build and test the kit

```sh
docker build -f tooling/module-kit/Dockerfile --build-arg REVISION="$(git rev-parse HEAD)" -t neoc-module-kit:dev .
REVISION="$(git rev-parse HEAD)" tooling/module-kit/smoke.sh neoc-module-kit:dev
```

`neoc-kit` is Luau (story 030, "Repository tooling is Luau"): `tooling/module-kit/neoc-kit` is a shell launcher that runs
`neoc-kit.luau` (its logic is `kit.luau`, `parts/` and `lib/`) on the pinned Lute, which the image carries as `/opt/kit/lute`
(`KIT_LUTE_BIN` names another; in a NeoC checkout the launcher uses `scripts/lute.sh`, the verified pinned Lute; `lute` on PATH is the last resort). The kit image has no Python.

The kit's own logic (the `lute` reference kind, doctor's name rules, the harness) has unit tests that need no image,
run by the pinned Lute (`scripts/lute.sh` fetches it). A few check the kit against neoc itself (the reserved namespaces,
the built-in names, the harness under neoc): they run the neoc `KIT_NEOC` names (default `neoc` on PATH, which the image
has), read neoc's sources from the checkout, and are skipped, saying so, without them:

```sh
KIT_NEOC=target/debug/neoc scripts/lute.sh run tooling/module-kit/test_neoc_kit.luau [filter]
```

Neither neoc nor the pinned Lute measures Luau line coverage (story 030, "Luau coverage for repository tooling"), so the
tests are the Python kit's 151 cases ported one for one (same names, spaces for underscores), all of which pass.

The build context is the repository root, filtered by [`Dockerfile.dockerignore`](Dockerfile.dockerignore) (the root
`.dockerignore` leaves the kit out of the neoc and neocloud images). [`smoke.sh`](smoke.sh), which images.yml runs on
both architectures for every build, checks the image's neoc against this checkout's ABI and commit, runs `doctor` and
`spec` on the [example module](example) (one function benched against OpenResty's cjson, ungated), holds both
coverage gates on it, checks that both fail on a copy with a line nothing runs and name that line (which shows that a
neoc process wrote the instrumented library's profile), checks that the kit refuses a library built for another
ABI, runs those unit tests in the image, checks that `doctor` refuses a reserved module name and a `@` grant and accepts
`@lute/process`, checks that a run with `KIT_LUTE_NOT_MEASURED` reports the Lute reference as NOT MEASURED, benches the
example against Lute when `KIT_SMOKE_LUTE` names a Lute 1.0.0 binary (images.yml gives it on linux/amd64, where
the published binary is optimised; on arm64 the smoke test says NOT MEASURED), asserting timings and matching results
and never a ratio, and runs `doctor --strict` twice: on the example, which is written as a module repository is, it must find
nothing but the rules the example cannot meet inside NeoC's tree (one crate at the repository root, the NeoC crates by
git pin, the workflows, the skills, the licence files) and the ungated bench; on a plain mlua module (the neoc-module test
fixture) it must refuse, naming the `one-pin` and `entry` rules.
