---
type: decision
decided_on: 2026-12-02
---

# No backward-compatibility or migration obligations before the first release

Decided by the user ("It's all prerelease, don't worry"). Until the first release, neoc owes no backward compatibility and no migration path: formats, flags, the ABI string and the bundle header may change.

## Rationale

Nothing is deployed that must keep working; keeping old shapes alive would cost more than it protects.

## Related

- Story: [Refuse a native module built for another neoc](../stories/011-refuse-a-native-module-built-for-another-neoc.md)
- Decision: [Compiled executables carry their grants and never prompt](010-compiled-executables-carry-their-grants-and-never-prompt.md)
