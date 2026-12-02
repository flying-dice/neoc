---
type: design
---
# Built-in module catalogue and the script environment

## API proposal

Reference for what a script can `require` without anything installed, and what it does not have. All names are public. Namespaces: `std:` mirrors the Rust standard library, `lib:` fills gaps and holds neoc's own modules, `vnd:` vendors a crate and is named after it. 60 modules are linked into every release (11 `std:`, 33 `lib:`, 16 `vnd:`). Purposes are one-line summaries read from the modules' own descriptions and names; where a purpose is inferred from the name only it says so.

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

### `vnd:`

| Module | Purpose |
|---|---|
| `vnd:agent_client_protocol` | The Agent Client Protocol, client side. |
| `vnd:bollard` | The Docker Engine API. |
| `vnd:hyper` | HTTP server. |
| `vnd:jsonschema` | JSON Schema validation (inferred). |
| `vnd:keyring` | The operating system's credential store. |
| `vnd:portable_pty` | Pseudo-terminals. |
| `vnd:quick_xml` | XML (inferred). |
| `vnd:rusqlite` | SQLite (inferred). |
| `vnd:serde_json` | JSON through the Rust crate (inferred). |
| `vnd:serde_yaml` | YAML (inferred). |
| `vnd:service_manager` | The operating system's service manager. |
| `vnd:sqlx_mysql` | MySQL (inferred). |
| `vnd:sqlx_postgres` | PostgreSQL (inferred). |
| `vnd:sysinfo` | Machine and process information. |
| `vnd:testcontainers_modules` | Disposable backing services. |
| `vnd:toml` | TOML (inferred). |

### Globals a script does not have

Removed from every engine, workers included: `load`, `loadstring`, `dofile`, `loadfile`, `getfenv`, `setfenv`, `newproxy`, `module`, `collectgarbage`, `gcinfo`, `string.dump`, `coroutine.close`, and the libraries `io`, `os`, `debug`, `utf8`, `vector`, `integer`. Present: the language libraries (`coroutine`, `table`, `string`, `math`, `bit32`, `buffer`), the base functions, `require`, `package`, and `_NEOC_ARGS` when arguments were given. The list is part of the contract (the earlier open question on it is answered here).

### Rules

- A module is found only through `require("<namespace>:<name>")`; there is no ambient global.
- An unknown name fails with `did you mean ...?` and the members of its namespace; `neoc.json` and `--allow` check namespaced names the same way.
- A module joins the catalogue by being added to neoc's source and released.

## Related

- Story: [Use the built-in modules for common needs](../stories/018-use-built-in-modules.md)
- Story: [Run a script with only the modules it was allowed](../stories/001-run-with-only-allowed-modules.md)
- Decision: [Bring the supply chain inside the runtime](../decisions/001-bring-the-supply-chain-inside-the-runtime.md)
