---
type: design
---
# Packages, bundles and compiled executables

## API proposal

### Domain model

| Type | Visibility | What it is |
|---|---|---|
| Package | Public | A folder, `.zip`, `.tar.gz` or `.tgz` holding an app's files. Entry is `main.luau`, or `"main"` / `"entry"` in `neoc.json`. |
| Bundle | Public | One `.luau` file: a header comment with the manifest, every literally required Luau file as a `package.preload` entry, then the entry script. |
| Executable | Public | A copy of neoc with a payload: the bundle, the carried module list, the native libraries (each at its path in the app) and the `.luaurc` files that lead to them. |
| Grants | Public | Modules allowed: `neoc.json`, flags, allow always answers. Allow once answers are not carried. |
| Native cache | **Private** | `$XDG_CACHE_HOME/neoc/native/<sha256>/` (else `~/.cache/neoc/native/`), where libraries are extracted. |

### Commands

| Command | Reads | Writes | Prints |
|---|---|---|---|
| `neoc run <dir\|app.zip\|app.tar.gz\|app.tgz> [flags] [-- args]` | The package | Native cache; trust file or `neoc.json` on allow always | The script's output |
| `neoc bundle <entry> -o <file>` | Entry, files found through `package.path`, `neoc.json`, `neocloud.json` | One `.luau` | `built <file>` |
| `neoc compile [dir] [--entry main.luau] [-o file]` | App, `neoc.json`, the built libraries its literal `require`s of a path or an alias reach (else on `package.cpath`), the `.luaurc` files on the way | `<dir>/<folder name>` by default, made executable, overwritten if present | `built <file>` |

`neoc bundle` and `neoc compile` take no permission flags and never prompt. `neoc compile` works from the app's folder and reads the nearest `neoc.json` from there upward.

### Limits

Archive at most 64 MiB, 32 MiB of files, 2,000 entries (files, folders and links count; folders count too), a path at most 240 characters. Links and hidden entries (dot-files, `node_modules`, `__MACOSX`) are skipped, except Luau's configuration files `.luaurc` and `.config.luau` outside a hidden folder, which a package carries so its aliases lead where they do on disk. An absolute path or one containing `..` refuses the whole package. The same limits apply to a folder.

### Failure behaviour

| Case | Result |
|---|---|
| Entry missing | `<path>: there is no main.luau (set "main" in neoc.json to name the entry)`; for `compile`, `<entry>: there is no script to run (--entry)`; for `bundle`, `there is no <file>`. |
| Over a limit | The error names the limit (`the package is over 64 MiB`, `the package holds more than 2000 entries`...). |
| Library not built at compile | `native module x is allowed in neoc.json but is not built: looked for <files>. Build it first, with cargo build --release in its crate, or take it out of "allow"`. |
| Library built for another neoc | Refused, as at run time (also at compile). |
| Module outside the carried set at run time | Refused, with "built without it". |
| Non-literal require | Not bundled; `neoc bundle` and `neoc compile` warn on stderr with the file and line, and so does an assignment to `package.path`, whose files are not followed. |
| Bundle header not valid | `a neoc-bundle of version N: this build reads version 1`, `the bundle's header is not closed`, or `... is not a JSON object`. |
| No home or cache folder | Stops, only where a folder is needed: an archive run (the trust store) and a library to extract (the cache): `cannot tell where to keep neoc's files`. |

### What an executable runs

The bundle's files are `package.preload` entries; any other Luau file is looked for from the working directory, as for a script (this is how a `@neoc/compile` executable, which embeds only its script, finds its files). The native libraries it carries are extracted to the native cache and reached at their paths in the app, through the `.luaurc` files it carries, which it reads before the working directory's; a path no carried library has is not a library. The executable never reads neoc's command line: every argument is the script's.

### Libraries a package or an executable carries

A package's library is extracted to the native cache and reached at its path in the package by an alias or a relative `require` (story 010, criteria 14 and 15); a path the package does not carry is not a library, so an alias that leaves the package reaches nothing. For an executable, `neoc compile` follows each literal `require` of a path (`./`, `../`) or an alias (`@x/...`) in the bundled files. A path is resolved from the requiring file's folder. An alias is resolved from the nearest `.luaurc` that defines it, between that folder and the app's, relative to that file's folder and whatever its case. The `<path>.<ext>` found is carried at that path when it is the library of a native grant, and so is each `.luaurc` read on the way. Not followed: aliases in `.config.luau`, `@self`, and names built at run time. A grant no literal `require` leads to is looked for on `package.cpath`. The payload's header lists the carried files beside the libraries (`"files"`, absent in executables built before them).

## Notes

NeoCloud shares the reading of packages and bundles. NeoCloud differs in policy: it refuses native files in a package, and modules are granted by an operator (see the index, open questions 12 and 13). The bundle header's `allow` is for hosts; `neoc run app.luau` does not read it.

## Related

- Story: [Run an app from a folder, a zip or a tar.gz](../stories/007-run-an-app-from-a-folder-or-archive.md)
- Story: [Ship an app as one bundle file](../stories/014-ship-an-app-as-one-bundle-file.md)
- Story: [Compile an app to one executable](../stories/015-compile-an-app-to-one-executable.md)
- Story: [Run a compiled executable under zero trust](../stories/016-run-a-compiled-executable-safely.md)
- Story: [Embed the runtime with my own policy and source](../stories/019-embed-the-runtime.md)
- Decision: [Compiled executables carry their grants and never prompt](../decisions/010-compiled-executables-carry-their-grants-and-never-prompt.md)
- Decision: [Share one implementation of loading and packaging with NeoCloud](../decisions/011-share-one-loading-and-packaging-implementation.md)
- Decision: [Ship as one bundle file, as a package, or as an executable](../decisions/012-ship-as-a-bundle-or-a-package.md)
- Decision: [Read a package into memory, under limits](../decisions/014-read-packages-into-memory-under-limits.md)
- Decision: [An executable is a copy of neoc with the app appended](../decisions/018-an-executable-is-a-copy-of-neoc.md)
