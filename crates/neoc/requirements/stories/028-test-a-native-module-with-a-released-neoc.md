---
type: story
importance: "Must have"
---

# Test my native module with a released neoc

As a core engineer who keeps a native module in its own repository, I want to download a released `neoc` and test my library with it, so that my repository carries no test host of its own and the binary that tests the module is the one that will load it.

## Acceptance criteria

- A release (tag `vX.Y.Z`) publishes `neoc-<target>` for `x86_64-unknown-linux-gnu`, `aarch64-unknown-linux-gnu` and `aarch64-apple-darwin` (and the Windows executable), with `SHA256SUMS` and `neoc-module-abi.txt`. There is no Intel macOS binary ([decision 039](../decisions/039-intel-macs-are-not-supported.md)). The Linux binaries need glibc 2.35 or later.
- Before publishing, each Linux and macOS binary, stripped as shipped, loads a native module built against `neoc-module` at the same commit, refuses it without a grant, and reports the same ABI as the other binaries.
- `neoc --version` names the version, the commit and the native module ABI; `neoc module abi` prints the ABI string alone.
- `neoc module check LIBRARY [--name NAME]` reads the file without opening it. When the file exports `neoc_module_abi` and `luaopen_<name>` and carries this neoc's ABI string, the command prints that string and exits 0. Otherwise it names what is wrong and exits 1. By default, the name is the file name without a leading `lib` and without its extension.
- A module repository pins `neoc-module = { git = "https://github.com/flying-dice/neoc", tag = "vX.Y.Z" }` to match the binary of the same tag. `neoc init --kind rust-lib`, run by a released binary, writes that tag. `neoc-module` builds with Rust 1.88 or later (the least mlua 0.12 and the spec tools declare); it does not require neoc's toolchain pin.
- `for t in tests/*.luau; do neoc run --no-prompt --allow <module> "$t" || exit 1; done` runs test scripts against the library, which they require through an alias in the repository's `.luaurc` (`require("@<module>")`; `LUA_CPATH` finds nothing since NEOC-728), one script per run, neoc's flags before it. A failing `assert` exits 1. Without the grant, `require` is refused.
- `@neoc/io` readers (`io.from_string`, `fs.open`) and writers (`io.buffer`, `fs.create`) can be passed directly to a native module that calls `read_all` or `write`. `io.buffer():contents()` returns the bytes written.
- `@neoc/time.monotonic_ns()` returns whole nanoseconds on the monotonic clock as a number, for timing loops without allocating an `Instant`.
- The host publishes mlua's array metatable in the Lua registry under `neoc.array_metatable` (`neoc_module::ARRAY_METATABLE`). `@neoc/json`'s `to_table` marks arrays with that metatable. A module can therefore tell a JSON `[]` from `{}`, and neoc's own encoders write it back as `[]`.
- The reusable workflow `.github/workflows/native-module-ci.yml` downloads the matching release binary on macOS and verifies its checksum, checks the library and runs the module's spec against it; on Linux it uses the module kit image of the same version ([story 029](029-develop-a-native-module-at-one-neoc-version.md)).
- `scripts/install.sh` installs only the products named: `neoc` (the default) installs NeoC alone, `neocloud` NeoCloud alone, and both when both are named, each checked against `SHA256SUMS`. When a Windows CMD pipeline pipes it into legacy `bash.exe` or `wsl.exe` (WSL set, script on stdin, shell parent exactly `/init`), it refuses before any request or write and says to use `install.ps1` for native NeoC or to open a WSL shell first for Linux binaries. The same pipeline typed in a WSL shell, outside WSL, and a script file run by name still install. The README gives NeoC and NeoCloud their own install paths; there is no native Windows NeoCloud binary. Checked by `scripts/install.check.luau`.

**Status today:** criteria 3, 4, 6, 7, 8 and 9 were met locally on arm64 macOS with a scratch `toml` module (see [design 007](../designs/007-vendored-native-plugins.md#module-repository-workflow)). `crates/neoc/tests/modules.rs` covers `module check`, `--version` and the array marker. Criteria 1, 2, 5 (the tag pin) and 10 run only in GitHub Actions on a tag or in a module repository and have not run yet.

## Notes

`*.test.luau` files are not summarised by `@neoc/test` (open question 20, [NEOC-561](https://flying-dice.atlassian.net/browse/NEOC-561)). Until that is decided, a module's test scripts should fail through `assert` or a raised error. Alternatively, name `@neoc/test` files `*.test.lua`.

Profiling: `NEOC_TRACE_ENDPOINT=<otlp-http-url>` exports the runtime phase spans (`vm.engine`, `vm.execute`) of a `neoc run`. A sampling profiler (`perf`, `samply`) works on the shipped binary. The release strips neoc's local symbols, but the module keeps its own.

## Related

- Story: [Build my native module with cargo and no surprises](013-build-a-native-module-with-cargo.md)
- Story: [Refuse a native module built for another neoc](011-refuse-a-native-module-built-for-another-neoc.md)
- Story: [Develop, bench and release my native module at one NeoC version](029-develop-a-native-module-at-one-neoc-version.md)
- Design: [Native module contract](../designs/004-native-module-contract.md)
- Design: [Distribute vendored modules as native plugins](../designs/007-vendored-native-plugins.md)
