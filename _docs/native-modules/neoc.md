# Writing, testing and shipping a native module

Start here if you want to give Luau a Rust library neoc does not carry: a parser, a codec, a driver. A native module is a shared library (`.so` on Linux, `.dylib` on macOS) built against one neoc release. It lives in its own repository, ships separately from neoc, and a script loads it with `require` once it is granted the library's name. Nothing is linked into neoc.

The steps, each below: **scaffold, build, load and grant, test, distribute**. Two checks protect users along the way: the [ABI check](#the-abi-check) and the [grant](#load-it-and-grant-it).

## 1. Scaffold

You need neoc (a release binary), a Rust toolchain and crates.io access. In a new folder:

```sh
neoc init hello_native --kind rust-lib
cd hello_native
```

This writes `Cargo.toml`, `src/lib.rs`, `.cargo/config.toml` (the macOS link setting), `.gitignore`, `neoc.json`, `.luaurc`, `example.luau`, `README.md`, `types/hello_native.d.luau`, `bench/kit.toml` and the release workflow. The `.luaurc` names cargo's output as the alias `hello_native` (`./target/release/libhello_native`), and `example.luau` requires `@hello_native`, so after the build `neoc run example.luau` works with no copy step. The library's name, the crate's `[lib]` name and the name in `neoc_module::module!(hello_native, api)` are one identifier; keep them in agreement. `neoc.json` already grants it.

The one dependency on neoc is `neoc-module`, which brings the mlua and mlua-ir this neoc was built with. Do not add an `mlua` of your own.

**What the scaffold pins.** `neoc-module` is pinned to the neoc that scaffolded it, so the module is built against the neoc that tests it:

| neoc | the pin in `Cargo.toml` |
| --- | --- |
| a release (`neoc --version` prints `0.3.0`) | `git = "https://github.com/flying-dice/neoc", tag = "v0.3.0"`: a published tag, so a fresh checkout builds |
| a development build | `git = ..., rev = "<the commit it was built from>"`. `neoc init` says so, and that the commit must be pushed to the repository before `cargo build` can fetch it |
| a development build, inside a checkout of neoc | `path = "../../crates/neoc-module"`, relative to your crate |

Use a release binary for a module you will publish. A module tested at one neoc version is tested at that version: pin one version for `neoc-module`, `neoc-module-spec`, the kit image and the workflows (see [one version](#distribute-it)).

## 2. Build

```sh
cargo build --release          # target/release/libhello_native.dylib (.so on Linux)
```

The author builds locally with Cargo. The GitHub publisher requests a separate release build on each supported runner.

## 3. Load it and grant it

To consume a published package, run `neoc install flying-dice/neoc-vnd-hyper@v0.1.1` in your project, then `require("@hyper")` in your script and `neoc run --allow hyper main.luau`. Installation checks the target archive, checksum, manifest and embedded library ABI before writing the alias. The supported native targets are Linux x64, Linux arm64 and macOS arm64. [Named installation](../packages/log/2026-12-10-install-before-sealing.md)

A native library is a module of `require`-by-string. It resolves where a `.luau` file would. Map an alias to it in `.luaurc`, or require it by relative path. Cargo names the file `libhello_native.<ext>`, so name it, or copy it to `hello_native.<ext>`:

```sh
echo '{ "aliases": { "libs": "./target/release", "mine": "./target/release/libhello_native" } }' > .luaurc
echo 'print(require("@libs/libhello_native") == require("@mine"), require("@mine").greet("alias"))' > main.luau
neoc run --no-prompt main.luau
# true	hello, alias
```

`require("./target/release/libhello_native")` reaches the same file. The same lines work on Linux and macOS: the extension is the system's own, and a library of the other system left beside it is not looked at. A library beside a `.luau` of the same name is ambiguous, as two Luau files would be.

**Grant by the library's name.** The name is the file's name up to its first dot, without a leading `lib`: `hello_native`, however the file was reached. The scaffold's `neoc.json` allows it; on the command line it is `neoc run --allow hello_native main.luau`, or `NEOC_ALLOW=hello_native`. An alias is never a grant: `--allow mine` is refused. A grant trusts everything the module can do, so say in your README what a script can do once it holds it.

Without a grant, `--no-prompt` makes the require a refusal (`permission denied for module "hello_native"`), and the library is never opened.

## The ABI check

A library is bound to the neoc that loads it. `neoc --version` prints the module ABI that neoc loads (`neoc-module/1 luau/... mlua/...`). Every library carries the one it was built for, and neoc compares the two strings before any of the library's code runs, however the library was reached.

```sh
neoc module check target/release/libhello_native.dylib    # .so on Linux
```

reads the file without running it, prints the ABI it was built for, and reports an ABI mismatch (exit 1) when the strings differ, naming both. The fix is always to rebuild against the neoc you run: pin `neoc-module` to that release's tag.

## 4. Test

A module needs no test host of its own: the release `neoc` is the host that loads it in production.

- **Spec.** `neoc-module-spec` (a dev-dependency, pinned like `neoc-module`) runs the standard features for every module, `require`, `types` and `performance`, then your own features in Gherkin, one `.feature` file per story. It needs a module repository, not the bare `neoc init` scaffold: a `bench/kit.toml`, a `tests/spec.rs` ending in `neoc_module_spec::run(...)` (a `[[test]]` target named `spec` with `harness = false`), and the rest of the layout. Start from [neoc-module-template](https://github.com/flying-dice/neoc-module-template), made from the reference module [neoc-vnd-simd-json](https://github.com/flying-dice/neoc-vnd-simd-json), and rename what its README says. Then, from the root of that configured repository, the [module kit image](../../tooling/module-kit/README.md) runs it: `docker run --rm -v "$PWD:/work" -v neoc-kit-cache:/cache ghcr.io/flying-dice/neoc-module-kit:0.3.0 spec` builds the library, checks its ABI, benches it against a reference and runs the spec. `doctor --strict` checks the pins and the repository's layout first.
- **Plain scripts.** A test is a Luau script that fails by raising, run once per script with neoc's flags before it: `neoc run --no-prompt --allow hello_native tests/codec.luau` (the script requires the library through your `.luaurc` alias). `@neoc/io` streams (`io.from_string`, `io.buffer`) can be passed to a module's reader and writer arguments, and `@neoc/time.monotonic_ns()` times loops. Also check the refusal, which needs every grant gone. Set the scaffold's `neoc.json` to `{ "allow": [] }` for the check (its `allow` is a grant too, and the nearest `neoc.json` is the one that counts, so an empty list also hides a parent folder's), leave `NEOC_ALLOW` unset, and run the `main.luau` from step 3: `neoc run --no-prompt main.luau`. It exits 1 with `permission denied for module "hello_native"`, and the library is never opened. Put the grant back afterwards.

[How-to in the crate's README](../../crates/neoc-module/README.md) · [Journal: the released neoc as test host](../extending-vm/log/2026-12-05-test-native-modules-with-the-released-neoc.md)

## Functions that wait

A function that waits for a network or a disk should not stop the script's other threads. Make it with `neoc_module::wait::async_function`, from a Rust future: it suspends only the thread that calls it. Do not give scripts something to poll. Bring your own runtime (neoc's cannot be shared), and use its `spawn_blocking` for a library that blocks. A neoc without this refuses such a module as it loads: `this module needs a neoc whose modules can wait`. [How-to in the crate's README](../../crates/neoc-module/README.md#functions-that-wait) · [Journal: a native module can wait](log/2026-12-22-a-native-module-can-wait.md)

A function that a library calls from its own threads waits the same way: its thread goes on with other work. So does a coroutine you make inside it, which carries on after the function has returned. For an object that is itself a future, use `neoc_module::wait::awaits`. [Journal: one way to wait](log/2026-12-23-one-way-to-wait.md)

To keep something for all of a library's threads, such as a cache or a pool, make an object of a Rust type that threads may share and hold it in a Luau module or in a variable the function captures. It is one object for the whole script. A Lua table is not: each VM that runs your functions has its own copy, from the moment the function was handed to the library. Require your modules outside the function, not in it. [Journal: a module's objects are shared](log/2026-12-23-a-modules-objects-are-shared.md)

## Ship it inside an executable

`neoc compile app` carries each library that `neoc.json` grants, where the app's literal `require` of a path or an alias reaches it inside the app's folder, and the `.luaurc` and `.config.luau` files read on the way from each bundled file, and each Luau file those `require`s reach, up to the app's folder: `native/hello_native.so` with `{ "aliases": { "libs": "./native" } }` and `require("@libs/hello_native")`, say. The executable then runs from any folder, and a `.luaurc` where it runs cannot change where the alias leads. `neoc compile` finds them with neoc's own resolver, the one `neoc run` uses, so it reads `.luaurc` and `.config.luau` exactly as the executable will: a trailing comma, single quotes and a `//` comment after the first key are fine; an unquoted key, a `--` comment, an unknown key, or a `//` comment straight after the opening `{` (mlua then runs the file as Luau) are not. A `.luaurc` the runtime cannot read is carried as it is, `neoc compile` warns naming it, and the executable fails at the `require` that reads it with the same message as `neoc run` ([journal](log/2026-12-08-compile-resolves-with-the-runtimes-resolver.md)). An alias in `.config.luau` (`return { luau = { aliases = { libs = "./native" } } }`) and `@self` in an `init.luau` reach a library the same way. A `.config.luau` runs once when compiled and again in the executable, so the aliases it returns must come out the same both times: compile carries the library its alias led to when compiled, and an alias that leads somewhere else at run time (from the time, the environment or a random value) finds no library there. Only configuration inside the app's folder is read: a `.luaurc` in the folder above the app is not, as `neoc run main.luau` from inside the app does not read it either, so an alias defined only there is not an alias of the executable. Each configuration file is read once, held to the package limits before it is read, and those exact bytes are what the executable carries. To find libraries, `neoc compile` reads at most 2,000 of the app's Luau files and 32 MiB of their source, and resolves at most 20,000 `require`s; past any of these it stops with an error naming the file and the limit, such as `lib/big.luau: the Luau files neoc compile reads to find the app's libraries would be over 32 MiB`. `neoc compile` never looks for a library by its bare name, and never where `LUA_CPATH` says: it refuses a granted library that no literal `require` of a path or an alias reaches, with the alias to add.

Use `neoc build` to seal an app with its installed libraries into a target-specific `.app.ntar`. `neoc run main.luau` loads the library from the development folder under its normal grant. To distribute the app, ship the sealed archive. [App archives and native packages](../../crates/neoc/requirements/designs/009-app-archives-and-native-packages.md)

The library must be built for the system the app runs on: a `.so` does not load on macOS.

[Journal: libraries ship inside compiled executables](log/2026-12-08-libraries-ship-inside-compiled-executables.md) · [Journal: compile resolves with the runtime's resolver](log/2026-12-08-compile-resolves-with-the-runtimes-resolver.md) · [Journal: the bare-name lookup is retired](log/2026-12-08-the-bare-name-lookup-is-retired.md)

## 5. Distribute

Ship the module from its own repository, never inside neoc or an app's release archive. The reusable `native-module-release.yml` workflow builds each supported system and publishes an archive with the library, its ABI and a checksum, and one `neoc-health-v1.json` that lists the packages and the CI snapshot of the release commit ([the contract](../../tooling/module-kit/README.md#ci-metrics-and-the-release-health-json)). Per module:

- **One neoc version everywhere.** `neoc-module` and `neoc-module-spec` at tag `vX.Y.Z`, the kit image `:X.Y.Z`, the workflows at `@vX.Y.Z`. The kit refuses a mismatch and says the fix.
- **One library per system and architecture, per neoc release.** The runtime compares only the ABI string, so two releases can share one and a library built for either loads under both; a library with a different string is refused as an ABI mismatch, naming both strings. Publish against one release anyway: the pins and the kit enforce that policy, and the ABI string only decides loading. Windows is not supported yet.
- **Tell users how to load it.** The README shows the `.luaurc` line, where to put the library, and the grant: for a module named `simd_json`, `{ "aliases": { "simd_json": "./native/simd_json" } }`, `require("@simd_json")` and `--allow simd_json`.
- **Names.** Never name a module `@neoc`, `@lute`, `@std` or `@batteries`: they are reserved, and the kit's `doctor` refuses them. A module is named for its library (`simd_json`), with no `@`.
- Anyone who can replace the file at the path can run code with the module's grant, because a native grant follows the name across rebuilds. Tell users to trust the source of the file.

The skill for module authors, [neoc-module-dev](https://github.com/flying-dice/neoc-module-dev-skill), carries these rules for coding agents. NeoCloud loads no native module until an app carries its own in its `.app.ntar` (NEOC-768): see [native modules on NeoCloud](neocloud.md).

## What changed, and what does not work

- **A bare name finds no library.** `require("hello_native")` never loads a native library, and `LUA_CPATH` and `package.cpath` change nothing (there is no `package.cpath`). The error names the alias to add: `{ "aliases": { "hello_native": "./path/to/libhello_native" } }` in `.luaurc` and `require("@hello_native")`, or `require("./path/to/libhello_native")`. [Journal](log/2026-12-08-the-bare-name-lookup-is-retired.md)
- **Libraries inside a compiled executable** are reached through an alias or a path: see [Ship it inside an executable](#ship-it-inside-an-executable). A package (folder, `.zip`, `.tar.gz`) that holds a library is refused: until the `.app.ntar` ([NEOC-767](https://flying-dice.atlassian.net/browse/NEOC-767)), run the script from its folder or compile it.

[Journal: native libraries through aliases](../require-uri/log/2026-12-07-native-libraries-are-required-through-aliases.md) · [Module names and lookup](../require-uri/neoc.md) · [Building a native module](../extending-vm/neoc.md) · [Native module contract](../../crates/neoc/requirements/designs/004-native-module-contract.md) · [Native modules live in their own repositories](../../crates/neoc/requirements/designs/007-vendored-native-plugins.md)

## Publish a version from the shared Git revision

The public greeting fixture ships checked archives for Linux x64, Linux ARM64 and macOS ARM64. Install it with `neoc install flying-dice/neoc-qualification-native@v0.1.0` and grant `greeting` to load it. [Hosted release checks and archive digests](../packages/log/2026-12-10-public-package-release-qualification.md)

A fresh `rust-lib` scaffold includes `bench/kit.toml`, its type declaration and a release workflow. The [public module template](https://github.com/flying-dice/neoc-module-template) supplies the fuller module kit layout, benchmark checks and specs. Both publish the library, declarations and manifest in checksummed per-target archives.

1. Set the module version in `Cargo.toml` and run `cargo build --release`. Review and commit the source, `Cargo.lock`, declarations and release workflow in the module's own Git repository.
2. Authenticate Git and `gh`. Run `neoc github share --repo OWNER/REPO` to share to an existing repository or add `--create public` to create one for public installation.
3. Run `neoc github publish 0.1.0` for crate version 0.1.0. The release workflow builds against its pinned neoc, checks each supported target and uploads its archive and checksum. Publishing waits for the release workflow. After a transient failure, retry the failed GitHub Actions run, then rerun the publish command at the same revision. If an interrupted upload left a draft, inspect it on GitHub. Verify the commit and all target archives and checksums before publishing it yourself, or choose a fresh package version.
4. A consumer runs `neoc install OWNER/REPO@v0.1.0`. Their app grants the library's name to load it. [Authoring evidence](../packages/log/2026-12-10-publish-from-a-shared-commit.md)

If GitHub has removed the release run history, rerun the publish command at the tagged commit. It verifies the published health record and checks each target archive's GitHub digest against its checksum.

For a native beta, set the crate version to a SemVer prerelease such as `0.2.0-beta.1`. The release workflow marks that version as a GitHub prerelease. Every publish checks the uploaded archives against their checksums, including retries after a successful Actions run. [Release discovery and retry checks](../packages/log/2026-12-10-prerelease-discovery.md)

If your module uses the official workflow from v0.3.3 or earlier, update the publisher and its matching SDK before sharing a new beta. Those workflow versions create stable GitHub Releases for all tags. [v0.3.3 publisher](https://github.com/flying-dice/neoc/blob/v0.3.3/.github/workflows/native-module-release.yml)

A released neoc pins its SDK and workflow to its release. A bare scaffold made with a development build pins both to its exact commit. That commit must be available in the upstream repository before the runners can build the matching runtime. For a scaffold created inside the neoc checkout, change the relative SDK dependency to the matching Git pin and regenerate Cargo.lock before sharing it.

When building neoc from a source export, set `NEOC_GIT_REV` to the full commit that supplied the source. A build without this revision or a release tag cannot generate a publishable native scaffold.
