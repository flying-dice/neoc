# Native modules on NeoCloud

NeoCloud loads no native module today. A node used to install the libraries its operator put where the node's `LUA_CPATH` named; that lookup is retired ([NEOC-728](https://flying-dice.atlassian.net/browse/NEOC-728)). What replaces it is the `.app.ntar`: an app built for one target carries its native libraries, checked when it is built and again when a node starts it ([decision 041](../../crates/neoc/requirements/decisions/041-an-app-ships-as-one-ntar-per-target.md)). NeoCloud does not run `.app.ntar` files yet ([NEOC-768](https://flying-dice.atlassian.net/browse/NEOC-768)), so for now:

- **Operators** install nothing. Unset `LUA_CPATH`: a node that has it set reads nothing from it and logs `LUA_CPATH is set but no longer read`, once, as it starts.
- **App authors** cannot use a native module in an app. A grant of one is refused with the reason, an app granted one cannot load, and an app VM has no native loader (no bare name, no `package.cpath`, no `package.loadlib`). A library inside an app's folder, archive or bundle is refused at deploy.

Module authors still build and test with neoc, where a library is reached through a `.luaurc` alias: [Native modules: scaffold to release](neoc.md).

[Making a native module available to apps](../extending-vm/neocloud.md) · [Journal: the bare-name lookup is retired](log/2026-12-08-the-bare-name-lookup-is-retired.md)
