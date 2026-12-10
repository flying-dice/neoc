# neoc

`neoc run` runs Lua (Luau) scripts on the neoc runtime: a curated standard library behind `require("@neoc/fs")` and
`require("@neoc/http")`, and native modules (Rust crates built and distributed separately, required through a `.luaurc` alias). Unsafe
Lua globals are stripped, and, as under Deno, a script loads **only the modules it was allowed**. Pure Luau needs
nothing.

```sh
neoc run [flags] script.luau [script args]   # flags first; every argument after the script is the script's
neoc script.luau [script args]               # as Lute's `lute script.luau`
neoc run [flags] -e 'print(1 + 2)' [snippet args]
```

`neoc run` reads its command line as `lute run` does ([decision 037](requirements/decisions/037-arguments-after-the-script-are-the-scripts.md)):
neoc's own flags (`--allow`, `-A`, `--no-prompt`, `-h`) come before the script, `run` takes one script (a file, a folder
or an archive), and every argument after it is the script's, as written: `neoc run main.luau --allow x -- y` hands the
script `--allow`, `x`, `--` and `y`, and grants nothing. `-e <source>` stands where the script would. To run several
scripts, run `neoc` once for each (`for f in tests/*.luau; do neoc run "$f" || exit 1; done`).

`neoc script.luau a b` is `neoc run script.luau a b`. It applies when the first argument names an existing file or
ends in `.luau` or `.lua`; any other first word that is not a command (`neoc bogus`) is an unknown command, status 2.

See the [neoc and NeoCloud concept guides](../../_docs/README.md) for advice on tuning, performance, the VM environment, permissions, extensions and imports.

Install packages in the project with `neoc install owner/repository@version`. The command resolves dependencies, checks this target's native archives and adds aliases for `require`. [Packages in neoc](../../_docs/packages/neoc.md)

## Getting started

```sh
neoc init my-app --kind app          # or luau-lib, rust-lib, app-rust; without --kind a terminal asks
cd my-app && neoc run main.luau
```

For a source build, `git clone https://github.com/flying-dice/neoc.git` and `cargo build -p neoc --release`. A native
module lives in its own repository ([design 007](requirements/designs/007-vendored-native-plugins.md)).

`neoc init [dir] [--kind app|luau-lib|rust-lib|app-rust] [--name n]` writes a project into `dir` (made if needed) and
never overwrites a file. The name is the folder's unless `--name` says otherwise; a module's name is it with `-` as `_`.

| Kind | Files | Then |
| --- | --- | --- |
| `app` | `main.luau`, `greet.luau`, `greet.test.lua`, `neoc.json` (`{ "allow": [] }`), `.luaurc` (strict), `README.md` | `neoc run main.luau` |
| `luau-lib` | `<module>.luau` (or a `<module>/init.luau` folder), `example.luau`, `<module>.test.lua`, `neoc.json`, `.luaurc`, `README.md` | `neoc run example.luau` |
| `rust-lib` | `Cargo.toml`, `src/lib.rs`, `.cargo/config.toml`, `.gitignore`, `neoc.json` (`allow`), `.luaurc` (the module's alias to cargo's output), `example.luau`, type declarations, release workflow, `bench/kit.toml`, `README.md` | `cargo build --release`, then `neoc run example.luau` |
| `app-rust` | `main.luau`, `.luaurc` (the module's alias to cargo's output), `neoc.json`, `.cargo/config.toml`, `README.md`, and the `rust-lib` crate in `rust/` | `cargo build --release --manifest-path rust/Cargo.toml`, then `neoc run main.luau` or `neoc compile` |

A Luau library exposes `init.luau` as its source archive entry. Once your library passes its example, commit the source and run `neoc github share --repo OWNER/REPO` and `neoc github publish 0.1.0`. Add `--create public` to share a new repository for named installation. [Publishing a Luau package](../../_docs/packages/neoc.md#share-a-library-on-github) · [Publishing a native package](../../_docs/native-modules/neoc.md#publish-a-version-from-the-shared-git-revision)

**Building with Cargo.** `neoc init` writes the crate. Build locally with Cargo, or use the native GitHub publish action to build on the release runners. The Rust kinds follow `dcs-studio`'s `rust-dll` template:

- One identifier is the package name, the `[lib]` name and the Lua module name (hyphens in the folder become `_`). It
  must be valid in Rust and in Luau: a leading digit, a keyword of either language, or a name the crate would collide with
  (`mlua`, `std`...) is refused with a message.
- `Cargo.toml`: `crate-type = ["cdylib"]` and one dependency, `neoc-module` (a path inside this repository, otherwise a
  git dependency at the revision this neoc was built from), which brings exactly this neoc's mlua and mlua-ir; its
  default `module` feature is mlua's module mode. Its own `[workspace]` keeps it out of any workspace around it. Don't
  set `panic = "abort"`.
- `src/lib.rs`: the API as an mlua-ir module, `#[mlua_ir::module("<ident>")] mod api { ... }`, then
  `neoc_module::module!(<ident>, api);`, which makes the `luaopen_<ident>` entry and the `neoc_module_abi` that says
  which neoc the library was built for: the style of every module repository
  ([neoc-module-template](https://github.com/flying-dice/neoc-module-template)).
- `.cargo/config.toml` replaces a `build.rs`: on macOS it passes `-undefined dynamic_lookup`, as the Luau C API is left to
  neoc. Cargo reads it from the folder it is run in and the ones above.
- `.luaurc` names cargo's own output as the module's alias, `{ "aliases": { "<ident>": "./target/release/lib<ident>" } }`
  (`./rust/target/...` in `app-rust`), so there is no copy step, and `example.luau` / `main.luau` require it as
  `require("@<ident>")`. `require` adds this platform's extension (`.dylib` on macOS, `.so` on Linux; Windows is not
  supported), and the module is the file's name without cargo's `lib`.
- No `Cargo.lock` is written: cargo resolves the dependencies when it first builds.

A crate scaffolded inside a checkout of this repository depends on `neoc-module` by a path relative to the crate; anywhere
else, by git, at the revision that `neoc` was built from.

### `neoc compile`

`neoc compile [dir] [--entry main.luau] [-o file]` makes one executable, `./<folder name>` by default, from pieces that are
already built. It runs no cargo. The executable is a copy of this neoc with a payload appended (the trailer `@neoc/compile`
writes): the app as a bundle (the entry and **every** Luau file it requires, as `neoc bundle` writes it), the modules
`neoc.json` allows, and the **native libraries** among them (the bare names in `allow`), each found where the app's
literal `require` of a path or an alias reaches it (with the `.luaurc` files that lead there), where your own
`cargo build --release` put it. A granted library a `require` leads to but that is not built yet is refused naming the file
looked for; one that no such `require` reaches (required by its bare name, or not at all) is refused, saying to build
it and require it through an alias; `LUA_CPATH` is never read. One built
for another neoc is refused as at run time. When the executable starts it extracts the libraries to
`~/.cache/neoc/native/<sha256>/`, reaches each at its path in the app and loads it with the usual ABI check. It needs no `neoc.json`, `target/` or Luau files
beside it, and never asks to widen its modules; an executable built before native libraries existed still runs.

## Permissions

Permission is per module (`@neoc/http`, `@neoc/fs`, ...). Allowing a module trusts the script with everything that module
can do (`@neoc/fs` reaches every file the user can); this is not an operating system sandbox.

### The prompt

When stdin and stderr are both terminals, the first `require` of a module that is not allowed pauses the script and asks:

```
⚠ neoc wants to load @neoc/http
  at scripts/fetch.lua:12   local http = require("@neoc/http")
Allow? [n]o / allow [o]nce / allow [a]lways (writes neoc.json) ›
```

- `n` or Enter: refuse. The `require` raises an error saying it was denied and how to allow it.
- `o`: allow it for the rest of this run, from any call site.
- `a`: allow it and add it to `neoc.json`, so the next run does not ask.

Anything else asks again. A module is asked about once per run, however often it is required (a refusal also holds
for the run). `--eval` asks the same, with the call site `<eval>:1`.

### Where "allow always" is written

For a script, `neoc.json` (below). For `neoc run <dir>`, the directory's own `neoc.json`, made if it is not there. An archive
(`.zip`, `.tar.gz`, `.tgz`) cannot be modified, so the answer is kept in a per-user trust file keyed by the archive's SHA-256,
`~/.config/neoc/trust/<sha256>.json` (`$XDG_CONFIG_HOME/neoc/trust/`), in the `neoc.json` format, and read on every later run
of the same archive: a changed archive has another hash and is asked about again. The prompt names the file it will write.

### A package's `allow` is a request

The `allow` list in the `neoc.json` of a directory, `.zip` or `.tar.gz` you run is what the package *asks for*, not what it
is given: you decide, as you do for a script. The first run asks once, naming the package and listing every module it asks
for:

```
⚠ app.zip asks to load these modules:
    @neoc/json
    @neoc/time
Allow? [n]o / allow [o]nce / allow [a]lways (writes ~/.config/neoc/trust/<sha256>.json) ›
```

`n` grants none of them (each is then asked about when it is required), `o` grants them for this run, `a` also records them in
the trust store, so the same package does not ask again: an archive's file is named for its hash (a changed archive asks
again), a directory's for the hash of its path. `--allow` and `-A` answer as usual. With no terminal, or with `--no-prompt`,
a package that asks for modules nobody allowed is refused before it runs, with the list and the fix: `--allow @neoc/json,@neoc/time`,
or run it once at a terminal and accept. The working directory's `neoc.json` plays no part.

### `neoc.json`

```json
{ "allow": ["@neoc/http", "@neoc/fs"] }
```

neoc looks for `neoc.json` in the current directory and then in each directory above it, as Deno does for `deno.json`.
"Allow always" updates the file it found, or creates `neoc.json` in the current directory when there is none. It keeps
the file's other keys as they are and keeps `allow` sorted. A file that is not valid JSON, or whose `allow` is not an
array of strings, stops the run with an error naming the file. A namespaced module name that does not exist (`@neoc/jsn`), in
the file or in a flag, is an error that lists the closest names. A bare name is a native module, checked only when its
library is required, so a misspelt one is not caught earlier.

`neoc.json` is the project's permissions: `allow` is what neoc reads from a script's. A package's own `neoc.json` also names
its entry with `"main"` (or `"entry"`), and any other key is kept as written when "allow always" rewrites the file.

### Flags

They come before the script (or `-e`): an argument after it is the script's, not neoc's.

| Flag | Effect |
| --- | --- |
| `--allow <module>` | Allow a module for this run. Repeat it or separate names with commas: `--allow @neoc/http,@neoc/fs`. |
| `-A`, `--allow-all` | Allow every module, without asking. |
| `--no-prompt` | Never ask, even at a terminal: a module that is not allowed is refused. |
| `NEOC_ALLOW=<modules>` | An environment variable, written as `--allow` takes its names (`NEOC_ALLOW=@neoc/http,@neoc/fs`), that allows them alongside the flags and `neoc.json` ([decision 030](requirements/decisions/030-environment-variables-configure-the-allow-list.md)). A process the script starts inherits it: a `neoc` that a script runs (through `@neoc/process` or `@lute/process`) is allowed the same modules, unasked. |

### Scripts, CI and pipes

With no terminal (CI, a pipe, a redirect) or with `--no-prompt`, a module that is not allowed is refused with an error
that shows the call site and the three fixes: add it to `neoc.json`, pass `--allow @neoc/http`, or pass `-A`.

```
  × require: permission denied for module "@neoc/http"
   ╭─[scripts/fetch.lua:12:14]
12 │ local http = require("@neoc/http")
   ·              ─────────┬─────────
   ·                       ╰── loaded here
  help: not allowed. Add "@neoc/http" to "allow" in neoc.json, run with --allow @neoc/http, or run with -A
```

### Compiled executables

`@neoc/compile` builds a single-file executable from a script (and `neoc compile` one from an app, above). The executable carries the modules the building script
had been granted (`neoc.json`, `--allow` and "allow always" answers; never an "allow once" answer) and never
prompts: any other module is refused, with an error saying it was built without it. Rebuild with the module allowed.
Building under `-A`, or with an executable built before permissions existed, gives an executable that loads any module.

## Your own modules

`require` is Lua 5.1's, as the manual's §5.3 "Modules" describes it, and `package` is its `package` table: `loaded`,
`preload`, `loaders`, `path`, `loadlib` and `seeall` (there is no `cpath`: native libraries are reached through
aliases, below). `require(name)` returns `package.loaded[name]` when it is there. Otherwise it asks each of
`package.loaders` in turn (the preload loader, then the Lua loader over `package.path`) for a loader function, calls it
with `name` and stores what it returns in `package.loaded` (`true` when it returns nothing). When none has one, the error
lists what each tried, and says how to require a native library through an alias:

```
module 'x' not found:
	no field package.preload['x']
	no file './x.luau'
	...
	if 'x' is a native library, it is not found by its bare name: add { "aliases": { "x": "./path/to/libx" } } to the .luaurc of your project and require("@x"), or require it by its relative path (require("./path/to/libx"))
```

- **Built-in modules** are `@neoc/<name>`, a mount of Luau's require-by-string that a project's own `neoc` alias never
  shadows, granted by that name. The permission policy is asked when one loads (the first `require`), never when a
  name is only looked up. The former names (`std:fs`, `lib:json`) are gone: requiring one says the new name.
- **Luau files** are found by `package.path`, templates tried in order, where `?` is the name with `.` as `/`
  (`require("a.b")` is `a/b.luau`). It starts as `LUA_PATH` (a `;;` in it stands for the default), else `./?.luau;./?.lua;./?/init.luau;./?/init.lua`;
  the extensions are the only change from Lua's default. A script may assign `package.path` and the loader uses whatever
  it holds when `require` runs. `./` is the working directory (for `neoc run main.luau`), the package's root (for a
  directory, `.zip` or `.tar.gz`, or a compiled executable). There is no other rule: a file requires its neighbours by name,
  from the root, whichever folder it is in. A file runs once, and a require cycle is an error (`loop or previous error loading module`).
  Files need no permission: they run in the same sandbox and can only use what was granted. A name is dotted identifiers,
  never a path (`require("../x")` says so).
- **Native libraries** are reached through an alias or a relative path, where a `.luau` file would resolve (decision
  033): with `.luaurc` `{ "aliases": { "my_lib": "./target/release/libmy_lib" } }`, `require("@my_lib")` opens
  `libmy_lib.so` (`.dylib` on macOS; not on Windows). A bare `require("my_lib")` never finds a library, and `LUA_CPATH`
  changes nothing. The library's name is its file's up to the first dot, without cargo's `lib`; its entry is
  `luaopen_<name>` (everything up to and including the first `-` is dropped). `package.loadlib(path, "luaopen_x")` opens
  one directly (`"*"` only links it). They run with the process's full power, so they need permission like any module,
  **named bare**: `--allow my_lib`, `"allow": ["my_lib"]`, never the alias, and the prompt says
  `native module my_lib (my_lib.dylib)` (the file as the script reached it, with a leading `./` dropped); the policy is asked as the library is about to load, for `loadlib` too. Built-in
  names keep their namespace. A library must have been built for this neoc (`neoc_module::abi!()`): it exports
  `neoc_module_abi`, and a library built for other Luau or mlua versions is refused with an error that names both builds
  (`neoc-module/… luau/… mlua/…`) and says to rebuild against the matching `neoc-module` with `mlua` pinned to this neoc's. Not on Windows.
- **Configuring** Luau files is the environment, as in Lua: `LUA_PATH`, and assigning `package.path` in the script;
  native libraries are configured by `.luaurc` aliases. `neoc.json` is not a search path: it holds `allow` (above), and a package's entry. An
  executable from `@neoc/compile` embeds only its script and resolves files and libraries at run time; `neoc compile` embeds them (above).

### Packages and bundles

A package is a project's files as one thing to hand on, read by the `neoc-package` crate (the same one NeoCloud uses):

- `neoc run <dir|app.zip|app.tar.gz|app.tgz>` runs the package's entry (`main.luau`, or `"main"` or `"entry"` in its
  `neoc.json`). `require` reads the package's files (`./` in `package.path` is its root; of a directory only the `.luau` and
  `.lua` files), and the modules its `neoc.json` allows are a request you confirm once (above), with the prompt for anything
  else, as for a script. A package carries no native library: one that holds a `.so`, `.dylib` or `.dll` is refused
  before anything runs, naming the file (run the script from its folder with an alias, or `neoc compile`; an app's native
  libraries will travel in its `.app.ntar`, NEOC-767). Archives are limited to 64 MiB, and a package to 32 MiB of files
  and 2,000 entries (a directory too); links and hidden files are skipped, and a path that is absolute or has `..` refuses the package.
- `neoc bundle main.luau -o app.luau` writes one `.luau` file holding the script and every Luau file it requires (found by
  `package.path`, from literal `require("name")`s). `neoc run app.luau` runs it as any script: each of those files is an
  entry of `package.preload`, so `require` inside a bundle is the engine's own, and `@neoc/*` and native
  requires go where they always do. The header comment carries the
  project's manifest (`neoc.json`'s `allow`, and a `neocloud.json` beside the script), which NeoCloud reads when the file is
  deployed. Native libraries are never inside a bundle. A `require` whose name is computed (`require(name)`,
  `require("mod_" .. kind)`) can't be followed: `neoc bundle` and `neoc compile` warn on stderr, naming the file and line,
  that the module is not included and will be looked up at run time.

## Embedding

`neoc_vm::make_engine()` still loads every registered module. An embedder describes `package` and `require` with a
`neoc_vm::PackageConfig` and builds the engine with `neoc_vm::package::make_engine(life, &config)`:

- `allowed` (`.allowing(&[...])`): the built-in modules `package.preload` offers.
- `policy` (`.policed(policy)`, an `Arc<dyn neoc_vm::modules::RequirePolicy>`): given the module name and the call site
  (`CallSite { chunk, line }`), `permit` returns `Ok(())` or the reason it was refused; `permit_native` is asked for a
  native library. Both are asked as an entry or library is about to load.
- `source` (`.reading(source)`): where the Lua loader reads files, any `neoc_vm::resolve::ModuleSource` (the file system,
  `MemorySource`, or your own); `./` in `package.path` is its root. The default reads none. `ModuleSource` has
  `read`, `exists` and `is_dir`, and one method for the failure of a read, `read_or_why(path) -> Result<Vec<u8>, String>`:
  when `require` has found a file and cannot read it, the error says `could not read module "<file>": <reason>` with the
  reason `read_or_why` returned for it (`FsSource` gives the operating system's, `permission denied`). Its default is
  `read`, with `it is gone or unreadable` as the reason, so a source needs no change unless it can say why a read failed.
  **Removed:** `ModuleSource::readable(path) -> bool` and the short-lived `ModuleSource::unreadable(path) -> Option<String>`,
  both of which the `lute` branch had before v0.3.0 and no release carried,
  so neoc v0.2.0's trait is unchanged for an implementer. neoc is prerelease and owes no compatibility
  ([decision 036](requirements/decisions/036-external-modules-move-after-lute-lands-as-v0-3-0.md)), so there is no shim.
  To move, for either removed hook (this concerns path requires; a dotted name looked up through `package.path` calls
  `read` and tries its next template when that fails): override `exists` so it answers whether the file is there from metadata alone (the
  default `exists` reads the file, so an unreadable one would look missing and `read_or_why` would never report it); a
  file that is there and cannot be read is then found and reported with its reason, not passed over as missing. An
  `unreadable` implementation becomes `read_or_why`: return the bytes, or the reason from the read just attempted
  (`fs::read(path).map_err(...)`); with a metadata-only `exists`, a module's file is opened once, to load it.
- `native` (`.loading_native(loader)`): a `neoc_vm::resolve::NativeLoader`, only if native code is allowed (`neoc-native`).
- `lua_path` stands in for `LUA_PATH`, for an embedder that carries its own. There is no library search path: a
  native library is reached by a path or an alias through the source's `library_file`, and a bare `require("name")`
  never finds one (its error says how to alias it). `cpath_first`, `lua_cpath`, `PackageConfig::cpath()` and
  `resolve::DEFAULT_CPATH` are gone with `package.cpath` (NEOC-728); a source that carries libraries, such as neoc's own
  for compiled executables, says where each is on the file system.

## Verify

- `features/`: the specification of the command line, one Gherkin feature per story of the [requirements](requirements/index.md)
  (tagged `@story-<id>`, with a `Story:` link in its description; each scenario is tagged `@ac-<n>` for the acceptance
  criteria it encodes). They run against the built `neoc` binary as a black box with cucumber-rs, as part of
  `cargo test -p neoc` on Linux, macOS and Windows, or on their own: `cargo test -p neoc --test features` (`NEOC=/path/to/neoc`
  tries another binary; scenarios tagged `@unix` are skipped on Windows; `@needs-docker` ones, which compare a script with `lute run` in Lute's pinned Docker image, run on Unix hosts, and `@needs-lute` ones, which check story 030's scoreboard (a Luau script) with the pinned Lute that `scripts/lute.sh` fetches, checks against its digest and caches in `.tools/` (`scripts/lute.ps1` on Windows), run everywhere; both fail, not skip, when their tool is missing; story 030 also needs the Lute checkout, `git submodule update --init crates/neoc-vm-lute/lute`). In CI the Linux lane owns the `@needs-docker` scenarios: it has Docker, so a missing one fails them there, and the macOS lane (no Docker on GitHub's macOS runners) leaves them out with `CUCUMBER_FILTER_TAGS='not @needs-docker'`. Linux and macOS run the `@needs-lute` scenarios; the Windows lane leaves both out with `CUCUMBER_FILTER_TAGS='not @needs-docker and not @needs-lute'`, which is also how to run the rest on a machine without Docker or the network. An undefined or skipped step fails the run. Stories
  move here from `spec/` one at a time; `bench.luau validate` (the inventory job) reads the tags into `coverage.csv`.
- `spec`: the vault as an executable acceptance suite, driving the built binary as a black box: `python3 -m venv spec/.venv && spec/.venv/bin/pip install -r spec/requirements.txt`, then `spec/.venv/bin/pytest spec/neoc -q` (add `--spec-report` for the criterion-by-criterion table). See `spec/README.md`.

## Profile a standalone run

From the repository root, build an optimized binary with debug symbols and capture a script. The command starts the local collector and Jaeger, then prints the folder containing the Markdown report, Perfetto timeline and raw spans.

```sh
cargo build --profile profiling -p neoc
crates/neocloud/benchmarks/diagnostics/capture.sh cli target/profiling/neoc run -e 'print(2 + 2)'
```

Each `cli.run` records execution mode and exit code. Expand `vm.engine` and `vm.execute` for engine initialization and Luau execution. Set `NEOC_TRACE_BRIDGE=1` to include individual host binding names. For a collector you manage, set `NEOC_TRACE_ENDPOINT` to its OTLP HTTP traces endpoint on the command itself. `OTEL_SERVICE_NAME` overrides the default service name of `neoc`. Leave the endpoint unset for ordinary runs.

Profiling covers inline snippets, files, packages, and self-contained executables built with this runtime. The root starts after argument and package preparation. An explicit process exit can interrupt active child spans. The CLI still records the exit code and attempts to flush completed spans. Script text, file paths, arguments, errors and application logs are excluded from the runtime span fields. See the [diagnostics guide](../neocloud/benchmarks/diagnostics/README.md) for native CPU sampling, heap snapshots and the portable trace report.
