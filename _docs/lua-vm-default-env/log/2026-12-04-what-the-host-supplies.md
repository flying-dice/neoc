# 2026-12-04 · Ask where a value came from

In the standalone CLI, a fresh script could inspect the type of `buffer`, use `math` and print its result without triggering a permission prompt. `os` and `io` both evaluated to nil. Porting a Lua script that reads `os.getenv` therefore requires an explicit choice: in neoc, request `std:env` for access to the process environment. [CLI environment contract](../../../crates/neoc/requirements/stories/001-run-with-only-allowed-modules.md)

In a hosted app, the useful equivalent is usually an app variable or secret from `neocloud:env`. The same distinction applies to data: an HTTP handler already owns the request it received. On a fresh node, the [example handler](../neocloud.md) returned `Ada` from a JSON POST with only `neocloud:http` granted. Reading a field from its JSON handle needs no separate import. Constructing a document through `require("lib:json")` does. [App environment API](../../../crates/neocloud/README.md) · [Decision on platform-provided values](../../../crates/neocloud/requirements/decisions/034-hand-platform-values-to-apps-without-a-grant.md)

Superseded on `os`: since [2026-12-06](2026-12-06-lutes-built-ins-read-only.md) a script starts with Lute's built-ins, `os` (time only) and `debug` among them. `io` and the process environment are still reached only through modules.
