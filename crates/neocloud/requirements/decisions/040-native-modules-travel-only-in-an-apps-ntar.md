---
type: decision
decided_on: 2026-12-08
---

# Native modules travel only in an app's `.app.ntar`

Decided by the product owner, 8 December 2026 ([NEOC-728](https://flying-dice.atlassian.net/browse/NEOC-728), breaking). The ticket's direction retires `LUA_CPATH` as a discovery input everywhere, NeoCloud's operator path included. Asked in the project's working thread whether to retire NeoCloud's path now or with NEOC-768, and again after review raised the interim gap, the owner chose to retire it now and accept the gap; the choice is recorded on [NEOC-728](https://flying-dice.atlassian.net/browse/NEOC-728?focusedCommentId=11487). A node no longer finds native modules through its `LUA_CPATH`: it reads no `LUA_CPATH`, offers no native module, refuses a grant of one, and an app VM has no `package.cpath` and no C loader. A node started with `LUA_CPATH` set says once, as it starts, that the variable is no longer read. An app's folder, zip, tarball or bundle still carries no native library and is refused at deploy if it holds one.

An app will carry its own native modules in its `.app.ntar`, checked against its grant and the node's ABI ([NEOC-768](https://flying-dice.atlassian.net/browse/NEOC-768); neoc's [decision 041](../../../neoc/requirements/decisions/041-an-app-ships-as-one-ntar-per-target.md)). Until that lands, apps on NeoCloud cannot load native modules.

Supersedes [Install native modules by the operator only](014-install-native-modules-by-operator-only.md).

## Rationale

neoc retired the bare-name lookup through `package.cpath` (a native module is reached through a `.luaurc` alias or a relative path, neoc's [decision 033](../../../neoc/requirements/decisions/033-native-modules-are-required-through-luau-aliases.md)), and NeoCloud shares one implementation with neoc ([decision 021](021-share-one-implementation-with-neoc.md)). Keeping an operator install step would keep a second way to find native code that apps will not use once the `.app.ntar` ships, and a node-wide search path is what made "every node needs it" hard to keep true. The accepted cost: between this change and NEOC-768, no app on NeoCloud runs native code.

## Consequences

- The heartbeat, the cluster view and `GET /api/apps/<app>/grants` keep their `native` lists, empty on every node, so the console and API contracts do not change shape.
- An app that declares a native module fails to load, naming NEOC-768; a grant of one is refused with the same reason.
- Operators unset `LUA_CPATH` on their nodes; nothing else is read in its place.

## Related

- Story: [Install native modules on a node](../stories/014-install-native-modules-on-a-node.md)
- Story: [Deploy as a zip, a tarball or a single file](../stories/004-deploy-as-a-zip-a-tarball-or-a-single-file.md)
- Decision: [Install native modules by the operator only](014-install-native-modules-by-operator-only.md) (superseded)
- Decision: [Load modules the way Lua 5.1 does](013-load-modules-as-lua-51-does.md)
