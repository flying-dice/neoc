---
type: decision
decided_on: 2026-12-02
---

# Load modules the way Lua 5.1 does

Module loading follows Lua 5.1 manual §5.3 exactly: an app requires its neighbour file, and `package.path` and `package.cpath` decide what is found. There is no `lib/` folder, no `--native-path` flag and no manifest key for modules.

## Rationale

Familiar behaviour that needs no documentation of our own, and the same in neoc and NeoCloud.

## Related

- Story: [Split an app across files](../stories/010-split-an-app-across-files.md)
- Story: [Install native modules on a node](../stories/014-install-native-modules-on-a-node.md)
