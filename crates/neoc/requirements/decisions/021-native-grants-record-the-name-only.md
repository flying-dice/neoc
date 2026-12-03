---
type: decision
decided_on: 2026-12-02
---

# Native allow always records the module name only

Decided by the user. Allow always for a native module records its bare name, as now, with no file hash. Rebuilding your own module never asks again; replacing the file on the search path inherits the trust given to the name.

## Rationale

Authors rebuild constantly and a prompt per build would be unusable. The cost, accepted: a different library with the same name, found earlier on `package.cpath`, loads without asking.

## Related

- Story: [Use a native module](../stories/010-use-a-native-module.md)
- Decision: [Local Luau files need no permission; native libraries do](005-trust-local-luau-files-but-not-native-libraries.md)
