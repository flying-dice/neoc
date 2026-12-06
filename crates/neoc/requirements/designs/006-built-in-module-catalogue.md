---
type: design
---
# Built-in module catalogue and the script environment

## API proposal

Reference for what a script can `require` without anything installed, and what it does not have. All names are public. Namespaces: `std:` mirrors the Rust standard library, `lib:` fills gaps and holds neoc's own modules. 44 modules are linked into every release (11 `std:`, 33 `lib:`). Any other crate is a native module, built and distributed separately and loaded by bare name from `package.cpath` ([design 007](007-vendored-native-plugins.md)); the sixteen `vnd:` modules neoc used to link left it that way. Purposes are one-line summaries read from the modules' own descriptions and names; where a purpose is inferred from the name only it says so.

### `std:`

| Module | Purpose |
|---|---|
| `std:collections` | Collection types (counters and the like). |
| `std:env` | Environment variables and process environment. |
| `std:fs` | File system access. |
| `std:io` | Readers and writers. |
| `std:net` | TCP listeners and sockets. |
| `std:path` | Path handling. |
| `std:process` | Child processes. |
| `std:task` | Cooperative tasks. |
| `std:thread` | Worker VMs (see [Workers never get more than the script that started them](../stories/025-workers-inherit-permissions.md)). |
| `std:time` | Time and durations. |
| `std:workers` | Process-level coordination, such as the shutdown signal. |

### `lib:`

| Module | Purpose |
|---|---|
| `lib:archive` | Tar and zip archives. |
| `lib:args` | Command-line arguments. |
| `lib:base64` | Base64 (inferred from the name). |
| `lib:cache` | A bounded in-memory cache. |
| `lib:chrono` | Dates and times (inferred from the name). |
| `lib:compile` | Build a standalone executable from a script. |
| `lib:compress` | Compression and decompression of bytes. |
| `lib:crypto` | Authenticated symmetric encryption. |
| `lib:csv` | CSV (inferred). |
| `lib:diff` | Text differencing. |
| `lib:glob` | Glob matching (inferred). |
| `lib:hash` | Cryptographic and non-cryptographic hashing. |
| `lib:hex` | Hex encoding (inferred). |
| `lib:hmac` | HMAC (inferred). |
| `lib:html` | HTML (inferred). |
| `lib:http` | HTTP client. |
| `lib:ini` | INI files (inferred). |
| `lib:json` | JSON. |
| `lib:log` | Structured logging. |
| `lib:mime` | MIME type detection. |
| `lib:pkey` | Asymmetric signing and verification. |
| `lib:random` | Random numbers (inferred). |
| `lib:regex` | Regular expressions (inferred). |
| `lib:semver` | Semantic versions (inferred). |
| `lib:tempfile` | Temporary files (inferred). |
| `lib:template` | String templating. |
| `lib:test` | Test runner and expectations. |
| `lib:text` | String utilities and case conversion. |
| `lib:tracing` | Spans and events. |
| `lib:unicode` | Unicode text handling (inferred). |
| `lib:url` | URLs (inferred). |
| `lib:vcr` | Recorded calls. |
| `lib:websocket` | WebSocket (inferred). |

### Globals a script does not have

Removed from every engine, workers included: `load`, `loadstring`, `dofile`, `loadfile`, `getfenv`, `setfenv`, `module`, `collectgarbage`, `string.dump` and the library `io`. `coroutine.close` is there, as in Lute: an engine with a scheduler makes it let the closed thread go (a `std:task` task ends as cancelled). Present, as Lute has them: the base functions (`gcinfo`, `newproxy` and `typeof` among them) and the libraries `coroutine`, `table`, `string`, `utf8`, `math`, `bit32`, `buffer`, `os`, `debug`, `vector` and `integer`, plus `require`, `package` and `_NEOC_ARGS` when arguments were given. Luau's `os` is `clock`, `date`, `difftime` and `time`, and its `debug` is `info` and `traceback`; neither reaches the file system, the network or the process.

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
