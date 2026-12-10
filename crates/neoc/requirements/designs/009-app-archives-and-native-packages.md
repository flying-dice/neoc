---
type: design
---

# App archives and native packages

How [decision 041](../decisions/041-an-app-ships-as-one-ntar-per-target.md) works. [`tooling/packaging-poc`](../../../../tooling/packaging-poc/README.md), a Python prototype, demonstrates the parts here except those listed at the end.

## The project manifest

One file. While NeoC pins Lute v1.0.0 it is `loom.config.luau`: Loom reads `package` and ignores the rest; NeoC reads `neoc`. When NeoC moves to a newer Lute, the `neoc` fields move to that Lute's manifest.

```luau
return {
	package = { name = "hasher", version = "1.0.0", dependencies = { hashkit = { rev = "v1.0.0", source = "…", sourceKind = "github" } } },
	neoc = { runtime = "0.3.0", entry = "main.luau", allow = { "fast_hash" }, targets = { "linux_x64", "macos_arm64", "windows_x64" } },
}
```

## A native package

*An additional binary index is deferred ([NEOC-759](https://flying-dice.atlassian.net/browse/NEOC-759)).* Today a native package's binaries are its per-target release archives, each with a `.sha256`, and its README gives the commands that fetch them (Developing). Later, the package's own manifest is to add `native`: the module author writes `module` and `alias`, and releasing fills in `abi` and one entry per target.

```luau
native = {
	module = "simd_json",           -- the library's name: what a grant names (decision 021)
	alias = "simd_json_native",     -- the binary's alias, when the package also has Luau of its own
	abi = "neoc-module/1 luau/740 mlua/0.12.2",
	binaries = {
		linux_x64 = { url = "…/neoc-simd_json-0.1.0-x86_64-unknown-linux-gnu.tar.gz", sha256 = "…" },
		macos_arm64 = { url = "…/neoc-simd_json-0.1.0-aarch64-apple-darwin.tar.gz", sha256 = "…" },
	},
}
```

A binary's `url` is the library itself or the release archive NeoC's `native-module-release` workflow already writes (the library, its types and a `manifest.json` naming them). The published package holds only what users get: its Luau, its types and this manifest. Nothing is taken from the source repository.

## Aliases

Developers write their own aliases; no tool writes them ([NEOC-761](https://flying-dice.atlassian.net/browse/NEOC-761), 8 December 2026). Neither runtime reads the installer's lockfile, and neoc mustn't start reading it, because Lute doesn't. The resolver reads `.luaurc`, so the app's `.luaurc` gives one alias for every name required anywhere in the app: the app's own dependencies, and each name an installed package requires.

```
.luaurc                       the app's aliases     { "rc": "./Packages/rc@v0.1.0", "simd_json": "./native/simd_json" }
Packages/<name>@<rev>/...     each package          as the installer wrote it
native/<module>.<ext>         each native library   this machine's, fetched by hand (Developing)
```

**One namespace.** A package's files find their aliases by searching upwards from the package's folder. The package ships no `.luaurc` of its own (Publishing a package), so that search reaches the app's. A package therefore requires each dependency by that dependency's package name, and its README lists those names. Two packages can't use one name for different things, and an app can't hold two revisions of one package. This is accepted for now.

**An alias points at the package's entry**, chosen by the pinned Lute's rules, not at the package folder: Lute 1.0.0 tries `src/init.luau`, `src/init.lua`, `init.luau`, then `init.lua` ([packagerun.cpp](https://github.com/luau-lang/lute/blob/v1.0.0/lute/cli/src/packagerun.cpp#L56-L75)). So a package whose only entry is `src/init.luau` is aliased to `Packages/<name>@<rev>/src`. NeoC's own directory resolution doesn't descend into `src`, so the alias names that folder itself. The rules follow the Lute version NeoC pins.

**Publishing a package.** The installer fetches the revision's source archive, so whatever the archive holds is installed. A package's own development `.luaurc` would hide the app's aliases from the package's files (`could not resolve child component`), so it is left out with `.gitattributes`: `/.luaurc export-ignore`. [Journal](../../../../_docs/packages/log/2026-12-08-a-packages-luaurc-hides-the-apps-aliases.md)

## Developing

All steps are manual, documented in the README of each package and in [the packages guide](../../../../_docs/packages/neoc.md); NeoC runs no step of its own.

1. Name the dependency in `loom.config.luau`.
2. Run `lute pkg install`. It writes `Packages/<name>@<rev>`, without aliases or binaries.
3. Add the aliases to `.luaurc`.
4. For a native package, fetch this machine's library by following the commands in its README: download the release archive, check its `.sha256`, unpack it, and rename the library into `native/`.

`neoc run main.luau` then works in the project folder. Building for another target takes that target's library and its sha256 from the developer ([story 033](../stories/033-ship-an-app-for-each-target.md)); nothing records them during development. The prototype's `link` step, with its `.neoc/deps` layout, generated per-package `.luaurc` files and `neoc.lock.json`, is not built.

## The `.app.ntar`

`<name>-<version>-<target>.app.ntar`, optionally `.gz` (`.zst` is reserved). An uncompressed tar, entries in name order with fixed times and owners, so a rebuild is byte-identical.

```
.luaurc                        the app's aliases, as the developer wrote them (see Aliases)
main.luau, lib/…               the app's files
Packages/<name>@<rev>/…        each package's Luau and types, as installed
native/<module>.<ext>          each native library, this target's, where its alias points
loom.config.luau               the project manifest
ntar.json                      the label
```

`ntar.json`:

| Field | Meaning |
|---|---|
| `format` | 1 |
| `name`, `version` | from the project manifest |
| `target` | `linux_x64`, `linux_arm64`, `macos_arm64` or `windows_x64` |
| `runtime`, `abi` | the NeoC release the app targets and its native ABI |
| `entry`, `allow` | the script to run and the grants it requests |
| `builtins` | each built-in module required, with the packages (or `app`) that require it |
| `files` | every other file's sha256 |

## Messages

| When | Message |
|---|---|
| no binary | `fast_hash@v0.1.1 has no binary for macos_arm64 (it has: linux_x64)` |
| Windows | `simd_json@v0.1.0: native modules are not supported on Windows (decision 009)` |
| checksum | `fast_hash@v0.1.0 linux_x64: checksum does not match the sha256 given for it` |
| architecture | `linux_x64: binary is built for arm64, linux_x64 needs x64` |
| ABI | `fast_hash@v0.1.4 linux_x64: built for 'neoc-module/1 luau/741 mlua/0.12.2', NeoC 0.3.0 is 'neoc-module/1 luau/740 mlua/0.12.2'` |
| self-contained | `fast_hash@v0.1.1 linux_x64: not self-contained, links libssl.so.3` |
| wrong target | `this is a macos_arm64 app; this machine is linux_x64` |
| built-in module | `this app needs @neocloud/http (used by app), which only neocloud provides` |
| wrong kind | `hasher-1.0.0.lib.ntar is a package to install, not an app to run` |

## Running

The runtime reads `ntar.json`, makes the one check, asks once for `allow` (keyed by the `.ntar`'s checksum, so a compressed copy is the same app), unpacks once to a folder keyed by that checksum (native libraries load from files; [decision 014](../decisions/014-read-packages-into-memory-under-limits.md) as amended) and runs `entry`. Released neoc 0.3.0 already runs the unpacked folder unchanged.

## Not in the proof of concept

The prototype predates the manual steps. It still runs its own `link` step and writes the `.neoc/deps` layout, per-package `.luaurc` files and `neoc.lock.json` that the Developing section drops. Entry selection: the prototype aliases a package's folder and expects a root `init.luau` (its shipping rule also leaves out `src/`).
The Mach-O and PE linkage checks (only ELF's is written); a registry of each runtime's built-in modules (the prototype compares namespace prefixes); NeoCloud deploying or admitting an `.app.ntar`; `neoc compile` from an `.app.ntar`; editor types; GitHub authoring ([story 041](../stories/041-author-a-package.md)) and named installation ([story 040](../stories/040-install-a-package-by-name.md)): the prototype serves its own artifact host.
