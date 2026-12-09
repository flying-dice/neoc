---
type: design
---
# Built-in module catalogue and the script environment

## API proposal

Reference for what a script can `require` without anything installed, and what it does not have. All names are public. Every built-in module is required as `@neoc/<name>` ([decision 029](../decisions/029-neocs-own-library-lives-under-neoc-and-stays-reference-first.md)); the two tables keep the groups the modules had as `std:` (mirroring the Rust standard library) and `lib:` (gap-fillers and neoc's own) before the rename. 45 modules are linked into every release (11 and 34). Any other crate is a native module, built and distributed separately and required through a `.luaurc` alias or a relative path ([decision 033](../decisions/033-native-modules-are-required-through-luau-aliases.md), [design 007](007-vendored-native-plugins.md)); the sixteen `vnd:` modules neoc used to link left it that way. Purposes are one-line summaries read from the modules' own descriptions and names; where a purpose is inferred from the name only it says so.

### Mirroring the Rust standard library (formerly `std:`)

| Module | Purpose |
|---|---|
| `@neoc/collections` | Collection types (counters and the like). |
| `@neoc/env` | Environment variables and process environment. |
| `@neoc/fs` | File system access. |
| `@neoc/io` | Readers and writers. |
| `@neoc/net` | TCP listeners and sockets. |
| `@neoc/path` | Path handling. |
| `@neoc/process` | Child processes. |
| `@neoc/task` | Cooperative tasks. |
| `@neoc/thread` | Worker VMs (see [Workers never get more than the script that started them](../stories/025-workers-inherit-permissions.md)). |
| `@neoc/time` | Time and durations. |
| `@neoc/workers` | Process-level coordination, such as the shutdown signal. |

### Gap-fillers and neoc's own (formerly `lib:`)

| Module | Purpose |
|---|---|
| `@neoc/archive` | Tar and zip archives. |
| `@neoc/args` | Command-line arguments. |
| `@neoc/base64` | Base64 (inferred from the name). |
| `@neoc/cache` | A bounded in-memory cache. |
| `@neoc/chrono` | Dates and times (inferred from the name). |
| `@neoc/compile` | Build a standalone executable from a script. |
| `@neoc/compress` | Compression and decompression of bytes. |
| `@neoc/crypto` | Authenticated symmetric encryption. |
| `@neoc/csv` | CSV (inferred). |
| `@neoc/diff` | Text differencing. |
| `@neoc/glob` | Glob matching (inferred). |
| `@neoc/hash` | Cryptographic and non-cryptographic hashing. |
| `@neoc/hex` | Hex encoding (inferred). |
| `@neoc/hmac` | HMAC (inferred). |
| `@neoc/html` | HTML (inferred). |
| `@neoc/http` | HTTP client. |
| `@neoc/ini` | INI files (inferred). |
| `@neoc/json` | JSON. |
| `@neoc/log` | Structured logging. |
| `@neoc/mime` | MIME type detection. |
| `@neoc/pkey` | Asymmetric signing and verification. |
| `@neoc/random` | Random numbers (inferred). |
| `@neoc/regex` | Regular expressions (inferred). |
| `@neoc/semver` | Semantic versions (inferred). |
| `@neoc/tempfile` | Temporary files (inferred). |
| `@neoc/template` | String templating. |
| `@neoc/test` | Test runner and expectations. |
| `@neoc/text` | String utilities and case conversion. |
| `@neoc/tracing` | Spans and events. |
| `@neoc/unicode` | Unicode text handling (inferred). |
| `@neoc/url` | URLs (inferred). |
| `@neoc/vcr` | Recorded calls. |
| `@neoc/websocket` | WebSocket (inferred). |
| `@neoc/yaml` | YAML (the four functions of the former `vnd:serde_yaml`; [story 039](../stories/039-read-and-write-yaml.md)). |

### Globals a script does not have

Removed from every engine, workers included: `load`, `loadstring`, `dofile`, `loadfile`, `getfenv`, `setfenv`, `module`, `string.dump` and the library `io`. `collectgarbage` is there, beyond Lute ([decision 038](../decisions/038-collectgarbage-is-offered-beyond-lute.md)): Luau's command-line options (`"collect"`, the default, and `"count"`) in `neoc run`, its workers and packages, and `"count"` alone in an engine built from `make_bare_engine` (a NeoCloud app). `coroutine.close` is there, as in Lute: an engine with a scheduler makes it let the closed thread go (a `@neoc/task` task ends as cancelled). Present, as Lute has them: the base functions (`gcinfo`, `newproxy` and `typeof` among them) and the libraries `coroutine`, `table`, `string`, `utf8`, `math`, `bit32`, `buffer`, `os`, `debug`, `vector` and `integer`, plus `require`, `package` and `_NEOC_ARGS` when arguments were given. Luau's `os` is `clock`, `date`, `difftime` and `time`, and its `debug` is `info` and `traceback`; neither reaches the file system, the network or the process.

The built-ins are read-only in `neoc run`, as in Lute: writing a library's field or a field of `_G` raises "attempt to modify a readonly table", and a script's own global (`x = 1`, `print = f`) is the script's and shadows the built-in. A module required by path (`require("./x")`, `@std/...`) has its own global table, as each Lute module does, so globals do not cross between it and the script; a module found by name shares the script's, as Lua 5.1 modules do. `package` stays writable: it is Lua's, and Lute has none. The list is part of the contract; the engine's `STRIPPED_GLOBALS` and `make_bare_engine` are its source ([story 001](../stories/001-run-with-only-allowed-modules.md), criterion 3).

### Rules

- A module is found only through `require("<namespace>:<name>")`; there is no ambient global.
- An unknown name fails with `did you mean ...?` and the members of its namespace; `neoc.json` and `--allow` check namespaced names the same way.
- A module joins the catalogue by being added to neoc's source and released; anything else is a native module ([design 007](007-vendored-native-plugins.md)).

## Related

- Story: [Use the built-in modules for common needs](../stories/018-use-built-in-modules.md)
- Story: [Run a script with only the modules it was allowed](../stories/001-run-with-only-allowed-modules.md)
- Decision: [Bring the supply chain inside the runtime](../decisions/001-bring-the-supply-chain-inside-the-runtime.md)
- Design: [Native modules live in their own repositories](007-vendored-native-plugins.md)
