---
type: decision
decided_on: 2026-12-02
---

# Support dynamic native modules on Linux and macOS only

Dynamic native modules work on Linux and macOS. Windows is not supported for them. This is a known limit.

## Rationale

mlua's module mode does not support Luau on Windows. The limit is stated up front rather than left to be discovered.

## Related

- Story: [Use a native module](../stories/010-use-a-native-module.md)
- Story: [Compile an app to one executable](../stories/015-compile-an-app-to-one-executable.md)
- Design: [Native module contract](../designs/004-native-module-contract.md)
