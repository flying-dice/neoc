---
type: story
importance: "Must have"
---

# Ship an app for each target

As an app developer, I want to name the NeoC release and the platforms I target and build once, so that I get one sealed file per platform that runs there with nothing to install and nothing to resolve.

## Acceptance criteria

1. The project manifest names the NeoC release the app targets, its entry, its grants and its targets (`linux_x64`, `linux_arm64`, `macos_arm64`, `windows_x64`); `neoc build` writes `dist/<name>-<version>-<target>.app.ntar` for each target, optionally gzip-compressed.
2. The archive holds the app's files, the app's `.luaurc` as the developer wrote it, each package as installed under `Packages/`, each native library for that target where its alias points, and `ntar.json` (design 009).
3. `ntar.json` records every built-in module the app and its packages require, with the package (or `app`) that requires each; a deprecated one is warned about, naming the package.
4. For a target, the build writes nothing and names the package and target when: a package has no binary for it; the target is `windows_x64` and the app has a native package (decision 009); a binary's checksum differs from the sha256 the developer gave for it; a binary is the wrong format or architecture for the target; it was built for another ABI than the targeted NeoC's; or it links a library outside the target's system base.
5. A pure-Luau app builds for every target, `windows_x64` included.
6. The same inputs give a byte-identical archive.
7. For this machine, the build works offline, from the native libraries already in the project. For another target, it takes each native library from a file or URL the developer passes, with its sha256. It fetches nothing else and never runs cargo.

**Status today (8 December 2026):** built by `neoc build` ([`crates/neoc/src/ntar.rs`](../../src/ntar.rs)) on the shared `neoc_package::ntar` writer. Checked by [`tests/ntar.rs`](../../tests/ntar.rs) and [`features/033-ship-an-app-for-each-target.feature`](../../features/033-ship-an-app-for-each-target.feature) on Linux x86-64 and Windows x64, and by a run on both with real inputs (Lute 1.0.0's `lute pkg install` of FlipbookBatteries and its transitive Lute package; the published simd_json 0.1.0 library on Linux) whose transcripts are kept with the A4 evidence.

- 1 and 2: met. The archive holds the app's files, the `.luaurc` as written, each package's Luau as installed, each native library for the target, `loom.config.luau` and `ntar.json`.
- 3: met for the modules the files require by literal name; a computed name is a warning naming the file and line. The deprecation warning (`<module> is deprecated; used by <package>`) is written by the shared sealer from a list the CLI supplies (`DEPRECATED` in `ntar.rs`); no built-in module is deprecated yet, so the list is empty and no warning can appear until one is.
- 4: met for a missing binary, Windows, a changed checksum, the wrong architecture, another ABI and a Linux library outside the base, each naming the package and the target, with nothing written. Mach-O and PE linkage is not checked (only ELF's is written), and a macOS library was not exercised on a macOS machine.
- 5: met. A pure-Luau app builds for all four targets, `windows_x64` included.
- 6: met. The same inputs give the same bytes, in any folder and on both systems; the `.gz` has the same digest.
- 7: met for this machine's libraries and for libraries given as files (`--native`, `--sha256`). A URL is deliberately not taken: neoc fetches nothing, at build or at run (decision 023), so the developer downloads the library, checks it and passes the file, and the build verifies its sha256. The criterion's "file or URL" is read as the file the developer fetched from the URL.

## Decisions made in the build

The task left these to the implementer; each is covered by a test.

- `neoc build` takes `--project`, `--target` (repeatable), `--out` (default `dist` in the project), `--gzip`, `--native <TARGET>:<PATH>=<FILE>` and `--sha256 <TARGET>:<PATH>=<HEX>`. It takes no positional argument, so `neoc build x.luau` remains a usage error (exit 2).
- The manifest is `loom.config.luau`. Its `neoc` table has `runtime`, `entry`, `allow`, `targets` and `exclude`; another field is an error. The file is evaluated, never run: a Luau state with no library but `string`, `table`, `math` and a few pure functions, a 16 MiB memory limit and a 2-second limit; what it returns must be plain data. The release must be the one building: `neoc.runtime` differing from this neoc is refused, since only this neoc knows its ABI.
- An app carries every file of the project except hidden files and folders (but `.luaurc`, `.config.luau` and `neocloud.json`, carried as written, below), `target/`, `dist/` and the output folder, `node_modules`, `loom.lock.luau`, `neoc.json`, `*.ntar[.gz]` and what `neoc.exclude` names. Under `Packages/` it carries Luau, Luau's configuration files and native libraries, not tests (`*.test.luau`, `*.spec.luau`) or documentation. A link is refused, not followed.
- The install is checked before anything is written: every `installPath` of `loom.lock.luau` (direct and transitive) and each direct dependency's `Packages/<name>@<rev>` is a folder, and every alias of the app's `.luaurc` leads to something the app carries. `lute pkg install` is never run.
- A library in the project is this machine's. For the machine's target it is used offline, with an optional `--sha256`. For another target, no project library is used: each is the file given with `--native`, whose `--sha256` is required.
- `neocloud.json`, when the project has one, is carried exactly as written (its bytes are hashed in `ntar.json`), because NeoCloud reads its `resource_allowlist`, `apis`, exports and identity from the archive. `neoc.json` is not carried: the request is `neoc.allow` in the manifest.
- A dependency whose Loom spec has a `name` is installed as `Packages/<name>@<rev>`, whatever key the project gave it; the install check looks for that folder.
- Every target is sealed before any file is written, so a refusal for one target writes nothing for any.

## Related

- Decision: [An app ships as one `.app.ntar` per target](../decisions/041-an-app-ships-as-one-ntar-per-target.md)
- Design: [App archives and native packages](../designs/009-app-archives-and-native-packages.md)
