# YAML in a NeoCloud app

NeoCloud offers `@neoc/yaml` to apps: the same module as in neoc (see [YAML in neoc](neoc.md) for its functions, errors and limits), listed in the catalog as "Read and write YAML (no file or network access)". It reaches no file, network or node resource, so granting it adds nothing but the parser.

An app uses it in three steps, as with any `@neoc/*` module:

1. Declare it in `neocloud.json`: `"apis": ["neocloud:http", "@neoc/yaml"]`. A name that is not in the catalog is refused at deploy.
2. A person grants it (console Environment, `/api/apps/<app>/grants`, or the MCP `grant_module` tool). A release that declares it with no grant is held as `needs-approval`.
3. The app requires it: `local yaml = require("@neoc/yaml")`.

An app that requires it without the grant fails at that line with `@neoc/yaml isn't granted to <app>: declare it in neocloud.json "apis" and grant it (console: Environment)`. A decoded document is a Lua table, not a `@neoc/json` handle, so a large document costs the tables it becomes.

Journal: [YAML is a built-in module](log/2026-12-08-yaml-is-a-built-in-module.md) · [App grants](../permissions/neocloud.md)
