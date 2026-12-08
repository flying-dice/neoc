# 2026-12-06 · The vendor modules left neoc and NeoCloud

neoc no longer links the sixteen vendor modules it used to offer under `vnd:` (TOML, YAML, XML, JSON Schema, SQLite,
MySQL, PostgreSQL, Docker, the keyring, pseudo-terminals, the service manager, an HTTP server and the rest), and
NeoCloud no longer offers or grants them. `vnd:` is not a namespace any more: `require("vnd:toml")` fails as an unknown
module. This supersedes [the source-split entry](2026-12-04-native-code-has-two-installation-steps.md), which said the
`vnd:*` registrations still shipped.

Each of those crates is a native module in its own `flying-dice/neoc-vnd-<name>` repository, built on `neoc-module`,
`neoc-module-spec` and the module kit, and distributed separately. A script that used `vnd:toml` installs the `toml`
native module on `LUA_CPATH` and requires it by its bare name (`require("toml")`, `--allow toml`); on NeoCloud the
operator installs it on every node and grants it per app.

Holds from neoc 0.2.0. [Design 007](../../../crates/neoc/requirements/designs/007-vendored-native-plugins.md) ·
[Built-in modules](../../../crates/neoc/requirements/stories/018-use-built-in-modules.md)

Superseded on 2026-12-08 for `LUA_CPATH` and bare names: [the bare-name lookup is retired](../../native-modules/log/2026-12-08-the-bare-name-lookup-is-retired.md); a library is reached through a `.luaurc` alias or a relative path.
