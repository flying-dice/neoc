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

The package's own manifest adds `native`. The module author writes `module` and `alias`; releasing fills in `abi` and one entry per target.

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

A dependency is required by the alias its importer chose, which may differ from the package's name (`fh = { name = "fast_hash", ... }`, then `require("@fh")`). The mappings come from the installer's dependency edges, per importer: the project's own `dependencies` for the app, and the lock's edges for each package. One layout carries them, the same in development and in an archive:

```
.luaurc                      the app's aliases          { "hashes": "./<base>/hashkit@v1.0.0/hashkit" }
<base>/<key>/.luaurc         one package's aliases      { "fh": "../fast_hash@v0.1.0/fast_hash" }
<base>/<key>/<name>/...      the package                init.luau, other Luau, types, native/<module>.<ext>
```

**An alias points at the package's entry**, chosen by the pinned Lute's rules, not at the package folder: Lute 1.0.0 tries `src/init.luau`, `src/init.lua`, `init.luau`, then `init.lua` ([packagerun.cpp](https://github.com/luau-lang/lute/blob/v1.0.0/lute/cli/src/packagerun.cpp#L56-L75)). So a package whose only entry is `src/init.luau` is aliased to `<base>/<key>/<name>/src`, in development and in an archive alike, and every file the entry can reach ships, `src/` included. NeoC's own directory resolution does not descend into `src`, so the alias names that folder itself. The rules follow the Lute NeoC pins.

Luau looks up an `init.luau`'s aliases from the folder above its package, and the package's other files' from their own folder upwards, so the one `.luaurc` at `<base>/<key>` serves every file of that package and no two packages share one. A native package's binary is under its own `alias` in its package's `.luaurc`; a native package with no Luau of its own is its binary, under whatever alias its importer chose.

## Developing

Installing uses the pinned Lute's package workflow (Loom today). It neither writes aliases nor fetches binaries, so one NeoC step follows it (`link` in the proof of concept). It writes the layout above under `.neoc/deps` (`<base>`), with this machine's binary for each native package, checked against its checksum; the project's `.luaurc`, keeping the developer's own aliases; and `neoc.lock.json` beside the installer's lockfile, with every native package's binaries for every target and their checksums, so a build anywhere fetches exactly these bytes.

## The `.app.ntar`

`<name>-<version>-<target>.app.ntar`, optionally `.gz` (`.zst` is reserved). An uncompressed tar, entries in name order with fixed times and owners, so a rebuild is byte-identical.

```
.luaurc                                      the app's aliases, pointing inside the archive
main.luau, lib/…                             the app's files
Packages/<key>/.luaurc                       each package's aliases (see Aliases)
Packages/<key>/<name>/…                      each package's Luau and types
Packages/<key>/<name>/native/<module>.<ext>  each native package's binary for this target
loom.config.luau                             the project manifest
ntar.json                                    the label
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
| checksum | `fast_hash@v0.1.0 linux_x64: checksum does not match neoc.lock.json` |
| architecture | `linux_x64: binary is built for arm64, linux_x64 needs x64` |
| ABI | `fast_hash@v0.1.4 linux_x64: built for 'neoc-module/1 luau/741 mlua/0.12.2', NeoC 0.3.0 is 'neoc-module/1 luau/740 mlua/0.12.2'` |
| self-contained | `fast_hash@v0.1.1 linux_x64: not self-contained, links libssl.so.3` |
| wrong target | `this is a macos_arm64 app; this machine is linux_x64` |
| built-in module | `this app needs @neocloud/http (used by app), which only neocloud provides` |
| wrong kind | `hasher-1.0.0.lib.ntar is a package to install, not an app to run` |

## Running

The runtime reads `ntar.json`, makes the one check, asks once for `allow` (keyed by the `.ntar`'s checksum, so a compressed copy is the same app), unpacks once to a folder keyed by that checksum (native libraries load from files; [decision 014](../decisions/014-read-packages-into-memory-under-limits.md) as amended) and runs `entry`. Released neoc 0.3.0 already runs the unpacked folder unchanged.

## Not in the proof of concept

Entry selection: the prototype aliases a package's folder and expects a root `init.luau` (its shipping rule also leaves out `src/`).
The Mach-O and PE linkage checks (only ELF's is written); a registry of each runtime's built-in modules (the prototype compares namespace prefixes); NeoCloud deploying or admitting an `.app.ntar`; `neoc compile` from an `.app.ntar`; editor types; the real publisher (NeoC's `native-module-release` workflow is unchanged) and installing from a revision the pinned installer fetches: the prototype serves its own artifact host.
