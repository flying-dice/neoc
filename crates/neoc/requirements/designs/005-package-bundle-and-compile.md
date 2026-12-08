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
| Executable | Public | A copy of neoc with a payload: the bundle, the carried module list, the native libraries (each at its path in the app) and the app's Luau configuration files (`.luaurc`, `.config.luau`). |
| Grants | Public | Modules allowed: `neoc.json`, flags, allow always answers. Allow once answers are not carried. |
| Native cache | **Private** | `$XDG_CACHE_HOME/neoc/native/<sha256>/` (else `~/.cache/neoc/native/`), where libraries are extracted. |

### Commands

| Command | Reads | Writes | Prints |
|---|---|---|---|
| `neoc run <dir\|app.zip\|app.tar.gz\|app.tgz> [flags] [-- args]` | The package | Native cache; trust file or `neoc.json` on allow always | The script's output |
| `neoc bundle <entry> -o <file>` | Entry, files found through `package.path`, `neoc.json`, `neocloud.json` | One `.luau` | `built <file>` |
| `neoc compile [dir] [--entry main.luau] [-o file]` | App, `neoc.json`, the built libraries its literal `require`s of a path or an alias reach, the `.luaurc` and `.config.luau` files neoc's own resolver reads for them and on the way from each bundled file, and each Luau file they reach, up to the app's folder | `<dir>/<folder name>` by default, made executable, overwritten if present | `built <file>` |

`neoc bundle` and `neoc compile` take no permission flags and never prompt. `neoc compile` works from the app's folder and reads the nearest `neoc.json` from there upward.

### Limits

Archive at most 64 MiB, 32 MiB of files, 2,000 entries (files, folders and links count; folders count too), a path at most 240 characters. Links and hidden entries (dot-files, `node_modules`, `__MACOSX`) are skipped. An absolute path or one containing `..` refuses the whole package. The same limits apply to a folder.

### Failure behaviour

| Case | Result |
|---|---|
| Entry missing | `<path>: there is no main.luau (set "main" in neoc.json to name the entry)`; for `compile`, `<entry>: there is no script to run (--entry)`; for `bundle`, `there is no <file>`. |
| Over a limit | The error names the limit (`the package is over 64 MiB`, `the package holds more than 2000 entries`...); for `compile`, also the bounds on what it reads to find libraries (below). |
| Granted library no literal `require` reaches at compile (not built, required by its bare name, by a name built at run time, or not at all) | `native module x is allowed in neoc.json, but no require of a path or an alias in the app reaches its library, and a bare require("x") no longer finds a native library: build it (cargo build --release in its crate, inside the app's folder), add { "aliases": { "x": "./path/to/libx" } } to the app's .luaurc and require("@x"), or require it by its relative path (...), or take it out of "allow"`. |
| A package holds a native library (`neoc run`) | `<package> holds the native library <file>, and a package (a folder, .zip or .tar.gz) carries no native libraries. Run the app's script from its folder instead (neoc run main.luau), ...; an app's native libraries will travel in its .app.ntar (NEOC-767)`. |
| Library built for another neoc | Refused, as at run time (also at compile). |
| Module outside the carried set at run time | Refused, with "built without it". |
| Non-literal require | Not bundled; `neoc bundle` and `neoc compile` warn on stderr with the file and line, and so does an assignment to `package.path`, whose files are not followed. |
| Bundle header not valid | `a neoc-bundle of version N: this build reads version 1`, `the bundle's header is not closed`, or `... is not a JSON object`. |
| No home or cache folder | Stops, only where a folder is needed: an archive run (the trust store) and a library to extract (the cache): `cannot tell where to keep neoc's files`. |

### What an executable runs

The bundle's files are `package.preload` entries; any other Luau file is looked for from the working directory, as for a script (this is how a `@neoc/compile` executable, which embeds only its script, finds its files). The native libraries it carries are extracted to the native cache and reached at their paths in the app, through the `.luaurc` files it carries. `neoc compile` carries the `.luaurc` and `.config.luau` files that neoc's own resolver reads for the literal `require`s, and on the way from each bundled file, and each Luau file they reach, up to the app's folder, as read, so a Luau file the executable reads from disk keeps the aliases it had in the app; no other folder of the app is read. Those are then the only configuration files it reads: a `.luaurc` or `.config.luau` where it runs is never read, so it cannot change where a shipped alias leads. An executable built before there were carried files, or by a script's `@neoc/compile`, reads them where it runs and finds a library its aliases lead to there, as it always did. A path no carried library has is not a library. The executable never reads neoc's command line: every argument is the script's.

### Libraries a package or an executable carries

A package carries no native library: `neoc run` refuses one that holds a `.so`, `.dylib` or `.dll` before anything runs or is asked, since with no `package.cpath` (retired in NEOC-728) and no `.luaurc` of its own (a package leaves its dot-files out) nothing could reach it; the `.app.ntar` is the only archive that carries native libraries ([decision 041](../decisions/041-an-app-ships-as-one-ntar-per-target.md)), and reaching them through an alias is its story's (034). For an executable, `neoc compile` asks the runtime's own resolver, never a parser of its own. It makes an engine as `neoc run` does, over the app's folder, in which no Luau file of the app is run (its `require` fails once the file is found) and no library is opened (the one a `require` would open is noted, and the `require` fails). From a chunk named as the executable names each bundled file, it requires, under `pcall`, each literal `require` of a path (`./`, `../`) or an alias (`@x/...`, `@self`) in that file, and an alias no configuration defines, which reads every configuration file on the file's way up to the app's folder. A Luau file inside the app that the resolver reaches is followed the same way. Finding the libraries is bounded on its own, apart from what is carried: at most 2,000 Luau files followed, 32 MiB of their source in all (each counted by the size the file system gives before it is read, and read no further, so one file over 32 MiB is never read), and 20,000 `require`s asked (each literal `require` of a path or an alias in a file read, and the one undefined alias asked from each file). Past any bound compile stops and names the file and the bound (`lib/big.luau: the Luau files neoc compile reads to find the app's libraries would be over 32 MiB`, `... would follow more than 2000 Luau files ...`, `... would resolve more than 20000 requires ...`). The resolver sees a configuration file only inside the app's folder: one above it (a `.luaurc` in the app folder's parent, reached from a bundled file named above the app or through an absolute path) is not there, as it is not in the executable, so it is neither read nor carried. One inside is counted against the package limits before it is read (by its size, read no further), read once, and the bytes the resolver resolved with are the bytes carried, never read again; one over the limits stops compile with the limit. So a path, an alias of `.luaurc` or `.config.luau`, the nearest definition winning, and each `.luaurc` are read exactly as the executable will read them: mlua runs a `.luaurc` that does not start with `{` and then `"` or `}` as Luau configuration, and Luau's JSON reader takes `//` comments after the first key, single or double quotes and trailing commas, and refuses an unquoted key, a `--` comment and an unknown key. The `<path>.<ext>` a `require` would open is carried at that path when it is the library of a native grant, and so is each configuration file the resolver read. A configuration file the runtime cannot read is carried as read, so the executable's `require` that reads it fails with the runtime's own message, as under `neoc run`; nothing is reached through it, and compile warns, naming the file and that message. A grant reached only through it is then reached by nothing, and refused. Only what is inside the app's folder is carried: an absolute alias, one that climbs out (`../`), or a link out of the folder reaches nothing. Not followed: names built at run time. Such a `require` gets no fallback at run time: a library is reached only at a path compile carried it at. There is no lookup by a bare name (decision 033; the `package.cpath` lookup was retired in NEOC-728): a native grant that no literal `require` of a path or an alias reaches, built (required by its bare name, by a name built at run time, not built yet, or not at all), is refused, with the alias advice, and no executable is written. `LUA_CPATH` is never read. What is carried is held to the package limits above (the bundle and each file count, each counted by its size before it is read, and its path at most 240 characters; the configuration files are counted as the resolver reads them, before the libraries), and each library is checked from the bytes carried, without being opened. The payload's header lists the carried files beside the libraries (`"files"`, always written by `neoc compile`, even empty; absent in executables built before them, and in a script's). A `.config.luau` runs once when compiled and again in the executable, so the aliases it returns must come out the same both times: compile carries the library its alias led to when compiled, and an alias that leads somewhere else at run time (from the time, the environment or a random value) finds no library there.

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
