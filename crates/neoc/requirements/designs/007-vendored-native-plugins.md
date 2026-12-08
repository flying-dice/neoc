---
type: design
status: DONE
---

# Native modules live in their own repositories

neoc's built-in modules are `@neoc/*` ([catalogue](006-built-in-module-catalogue.md); `std:` and `lib:` until story 030's M5).
Every other Rust crate a script uses is a **native module**: a library in its own repository, built and released
there, distributed separately from neoc and NeoCloud, and required through a `.luaurc` alias (`require("@<name>")`)
([native module contract](004-native-module-contract.md)).

## The vendor modules left neoc

neoc used to link sixteen vendor modules under a third namespace, `vnd:` (agent_client_protocol, bollard, hyper,
jsonschema, keyring, portable_pty, quick_xml, rusqlite, serde_json, serde_yaml, service_manager, sqlx_mysql,
sqlx_postgres, sysinfo, testcontainers_modules, toml). They were split into `flying-dice/neoc-vnd-<name>`
repositories, pinned for a while as Git submodules, and then removed from neoc and NeoCloud entirely (decided by the
user, 2026-12-06):

- neoc's workspace has no vendor crate, no submodule for one and no `vnd:` registration. `vnd:` is not a namespace:
  `require("vnd:toml")` is an unknown module like any other name neoc does not carry.
- NeoCloud offers no `vnd:` module and grants none. It loads no native module at all until an app carries its own in
  its `.app.ntar` (NEOC-768): a node no longer installs one from its `LUA_CPATH` (NEOC-728,
  [NeoCloud decision 040](../../../neocloud/requirements/decisions/040-native-modules-travel-only-in-an-apps-ntar.md)).
- YAML is the exception (decided by the user, 2026-12-08): `serde_yaml` is a battery, the built-in `@neoc/yaml` of
  [story 039](../stories/039-read-and-write-yaml.md), and not a native module; neither neoc nor NeoCloud needs the
  `neoc-vnd-serde_yaml` repository.
- Each `neoc-vnd-<name>` repository becomes a native module on the module kit when its owner converts it, and is
  released on its own. Until then it is not part of any neoc or NeoCloud release.
- Rust crates that neoc or NeoCloud use internally (for example a database driver in NeoCloud's store) are ordinary
  dependencies and are unaffected: what left is the Luau modules.

### Acceptance

- The workspace has no `crates/neoc-vm-vnd` folder and `.gitmodules` names no vendor repository.
- No crate, test, script, benchmark case, catalogue entry or NeoCloud manifest names a `vnd:` module.
- The [built-in module story](../stories/018-use-built-in-modules.md) and the catalogue list the `@neoc/*`
  modules only, and the spec checks the released binary against that list.

## How a native module is made

A native module repository is built on three pieces NeoC publishes at every release:

- `crates/neoc-module`: the SDK a module depends on (`neoc_module::abi!()`, mlua and mlua-ir at NeoC's pins, the
  module entry, the Lua-serde bridge). [How-to](../../../neoc-module/README.md)
- `crates/neoc-module-spec`: the Gherkin spec harness a module's tests run under.
- The module kit (`tooling/module-kit`), published as the `ghcr.io/flying-dice/neoc-module-kit:X.Y.Z` image: spec,
  benchmarks against OpenResty, unit benches, profiles and the coverage gates. [Kit](../../../../tooling/module-kit/README.md)

[flying-dice/neoc-vnd-simd-json](https://github.com/flying-dice/neoc-vnd-simd-json) is the reference module, and
[flying-dice/neoc-module-template](https://github.com/flying-dice/neoc-module-template) is the template a new module
starts from.

## Repository and release layout

- Each module has its own version and checked-in `Cargo.lock`, and pins the `neoc-module` SDK revision and mlua version
  of the NeoC release it is built against.
- The shared release workflow (`native-module-release.yml`) builds each supported OS and architecture in an isolated
  Cargo workspace and publishes an archive with the library, its target and ABI metadata, and a checksum.
- A library is a `.so` on Linux and a `.dylib` on macOS. Windows `.dll` artifacts wait until the loader and Luau module
  ABI support Windows and the release CI verifies the combination.
- A module keeps its crate's name without a prefix: the TOML module's library is `toml.so` / `toml.dylib`, its entry
  point `luaopen_toml` and its grant `--allow toml`. A script reaches it through an alias to that library (for example
  `require("@toml")`), never by a bare name: the bare-name `package.cpath` lookup is retired
  ([decision 033](../decisions/033-native-modules-are-required-through-luau-aliases.md)).
- On NeoCloud, nothing installs a library on a node: the operator's `LUA_CPATH` is ignored and native grants are refused
  until an app carries its own libraries in its `.app.ntar` (NEOC-768; NeoCloud decision 040).

## Module repository workflow

A module repository carries its module and its tests, not a test host. It builds with plain cargo and tests with a released `neoc`. [Story](../stories/028-test-a-native-module-with-a-released-neoc.md) · [How-to](../../../neoc-module/README.md#test-it-with-a-released-neoc)

1. Scaffold with `neoc init --kind rust-lib` from the release you will test with. It pins `neoc-module` at that release's tag and `mlua` at its version.
2. Build with `cargo build --release --locked`. Install the library as `<name>.so` or `<name>.dylib` where the repository's `.luaurc` alias `<name>` leads (or alias `./target/release/lib<name>`, as the scaffold does).
3. Check the library with `neoc module check <library>`. The command reads the file without opening it and prints the ABI string, which packaging can write into the archive's metadata.
4. Test with `for t in tests/*.luau; do neoc run --no-prompt --allow <name> "$t" || exit 1; done` (one script per run, neoc's flags before it, [decision 037](../decisions/037-arguments-after-the-script-are-the-scripts.md)). The scripts pass `@neoc/io` readers and writers (`io.from_string`, `io.buffer`) to stream arguments and time code with `@neoc/time.monotonic_ns()`. Also check that a run without the grant is refused.
5. Develop with the module kit image of the same version, `ghcr.io/flying-dice/neoc-module-kit:X.Y.Z` (`edge` for develop): `spec`, `bench` against OpenResty references, `units`, `profile`, and the two coverage gates `spec --coverage` and `coverage-units`. [Kit](../../../../tooling/module-kit/README.md)
6. In CI, call `flying-dice/neoc/.github/workflows/native-module-ci.yml@vX.Y.Z` with `neoc: X.Y.Z`: the kit on Linux x86-64 and arm64, the release binary on macOS arm64 (no Intel Macs: [decision 039](../decisions/039-intel-macs-are-not-supported.md)). Release with `native-module-release.yml@vX.Y.Z`. [Story 029](../stories/029-develop-a-native-module-at-one-neoc-version.md) · [How-to](../../../neoc-module/README.md#a-module-repository)

One NeoC version is pinned in three places (the kit tag, `neoc-module`, the workflow ref), and the kit and the workflows refuse a mismatch. The kit carries the neoc of the commit it is published from, so the paired comparison against OpenResty is part of NeoC.

The host and the module each link their own mlua, and therefore each has its own array metatable. neoc publishes its metatable in the Lua registry under `neoc.array_metatable` (`neoc_module::ARRAY_METATABLE`). `@neoc/json`'s `to_table` marks arrays with it. A module that must distinguish an empty array from an empty table compares a table's metatable by identity with its own `array_metatable()` and with the published one. Arrays that a module builds carry the module's metatable, so neoc's encoders do not recognise them as arrays. An empty array decoded by a module and then encoded as JSON by neoc becomes `{}`.

## Pilot evidence (2026-12-05)

A standalone `vnd_toml` project generated by `neoc init --kind rust-lib` built into an arm64 macOS `.dylib` with the pinned Git SDK dependency. Its `decode_string` parsed TOML and returned a structured syntax error. The library loaded from a separate `LUA_CPATH` directory in the CLI with the bare-name permission. The CLI refused calls when the library was missing or the permission was absent. A scratch NeoCloud node discovered the operator-installed library and ran it only for the app with the grant. This exercised one function of the existing TOML API. Its full I/O, encoding and declaration contracts remain part of the first extraction.

On 2026-12-05 a `toml` module built from the `neoc-vnd-toml` repository's `native/` source, with `neoc_module::abi!()` in place of its own ABI build script, was tested with a local release build of neoc on arm64 macOS. `neoc run --no-prompt --allow toml` decoded and encoded documents and round-tripped a document through `decode(io.from_string(...))` and `encode_to(doc, io.buffer())`. An empty array round-tripped whether the module decoded it or `@neoc/json` built it. A run without the grant was refused. A copy whose ABI string named another mlua was refused by both `neoc run` and `neoc module check`.

## Related

- [Build my native module with cargo and no surprises](../stories/013-build-a-native-module-with-cargo.md)
- [Native module contract](004-native-module-contract.md)
- [Support dynamic native modules on Linux and macOS only](../decisions/009-support-native-modules-on-linux-and-macos-only.md)
- [Built-in module catalogue](006-built-in-module-catalogue.md)
