# Packaging proof of concept

The workflow of [decision 041](../../crates/neoc/requirements/decisions/041-an-app-ships-as-one-ntar-per-target.md)
([design 009](../../crates/neoc/requirements/designs/009-app-archives-and-native-packages.md)), run end to end before it
is built into neoc. `./demo.sh` runs it from a clean state; [`transcript.txt`](transcript.txt) is its output.

Not product code: nothing builds or tests this folder, and CI ignores it.

Its `link` step predates the manual steps that replaced it: while developing, the developer writes the aliases and fetches
native libraries by hand ([design 009](../../crates/neoc/requirements/designs/009-app-archives-and-native-packages.md),
[the packages guide](../../_docs/packages/neoc.md)). The `.neoc/deps` layout and `neoc.lock.json` here are not built.

## What is real

- **Installing:** Lute v1.0.0's Loom (`lute pkg install`, through `scripts/lute.sh`).
- **Running:** released neoc 0.3.0, downloaded and checked against the release's `SHA256SUMS`, unchanged.
- **Native modules:** `fast_hash`, built from [`examples/fast_hash`](../../examples/fast_hash), and simd_json's published
  [v0.1.0 release](https://github.com/flying-dice/neoc-vnd-simd-json/releases/tag/v0.1.0) (Linux x86-64 and arm64, macOS
  arm64), built by NeoC's `native-module-release` workflow.

## What stands in for something

- `forge/`, served on `127.0.0.1:8765`, is an artifact host laid out the way Loom fetches (`<source>/archive/<rev>.zip`).
- [`tools/neoc_poc.py`](tools/neoc_poc.py) stands in for neoc subcommands: `release` and `release-from` (an author's
  release step), `link`, `build`, `run` and `inspect`.
- `fast_hash`'s macOS binary is a stub (a Mach-O header and the ABI string); simd_json's macOS binary is real.
- Every check (release, build and the check before running) is the prototype's Python, not neoc's. Its built-in module
  check compares namespace prefixes (`@neoc/`, `@neocloud/`, ...), not a registry of what a runtime provides.
- `run --host neocloud` runs that Python check with NeoCloud's prefixes; NeoCloud itself is not driven.

- Packages here have a root `init.luau`. The prototype aliases a package's folder and does not apply Lute's entry rules
  (`src/init.luau`, `src/init.lua`, `init.luau`, `init.lua`; design 009), and its shipping rule leaves out `src/`.

What the released `neoc` binary shows is narrower: it runs an unpacked app folder, unchanged, with every package and
native library resolved through one root `.luaurc`.

## The model

| Kind | What it is | Here |
|---|---|---|
| Package | Luau source with a manifest of its dependencies | [`packages/hashkit`](packages/hashkit) (wraps `fast_hash`, ships no binaries) |
| Native package | A package whose manifest also lists a binary per target, with checksums | [`packages/fast_hash`](packages/fast_hash), [`packages/simd_json`](packages/simd_json) |
| Bundled package | One sealed `<name>-<version>-<target>.app.ntar` per target | `apps/*/dist/` |

## The workflow

```
lute pkg install                 # Loom: Packages/<name>@<rev>, loom.lock.luau
neoc_poc.py link                 # .luaurc aliases, this machine's binaries, neoc.lock.json (every target's pins)
neoc run main.luau               # develop with plain neoc
neoc_poc.py build                # dist/<name>-<version>-<target>.app.ntar, one per target, or a refusal naming why
neoc_poc.py run dist/<app>.ntar  # the one check, ask once for grants, unpack once, run
```

## What the transcript shows

0. Authors publish only artifacts. Releasing refuses a binary that links OpenSSL, a Mach-O file given as Linux, and an
   arm64 library given as x64.
1. An app uses `hashkit`, which uses `fast_hash`; installed by Loom, it runs in the project folder on neoc 0.3.0.
2. Linux and macOS archives are built; Windows is refused for the native dependency (decision 009).
3. The Linux archive runs from another folder with an empty environment; the first run asks once.
4. A macOS archive on Linux and a `.lib.ntar` are refused; a `.gz` copy runs without asking again; rebuilds are identical.
5. A deprecated built-in module is reported with who uses it.
6. A pure-Luau app builds for Windows too.
7. An app using `@neocloud/http` is refused by `neoc run` and accepted by NeoCloud's check, with no host flag.
8. `fast_hash` 0.1.1 links OpenSSL: it runs in development on this machine, and the build refuses it.
   8b. `fast_hash` 0.1.4 claims another Luau release in its ABI: neoc refuses to load it, and the build refuses it first.
9. A tampered pin is refused.
10. simd_json becomes a native package from its real release archives; its types come from them too.
11. An app installs simd_json as two files (manifest and types, no Rust source), runs, and builds for Linux x86-64,
    Linux arm64 and macOS arm64 with the real binaries; Windows is refused.

## Running it

Needs python3, cargo, readelf and curl. `RUST_TOOLCHAIN=stable ./demo.sh` uses another toolchain than the repository's pin.
