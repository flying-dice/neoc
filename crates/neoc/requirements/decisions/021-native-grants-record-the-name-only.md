---
type: decision
decided_on: 2026-12-02
---

# Native allow always records the module name only

Decided by the user. Allow always for a native module records its bare name, as now, with no file hash. Rebuilding your own module never asks again; replacing the file on the search path inherits the trust given to the name.

## Rationale

Authors rebuild constantly and a prompt per build would be unusable. The cost, accepted: a different library with the same name, found earlier on `package.cpath`, loads without asking.

## Amended by decision 033 (8 December 2026)

There is no search path any more: a library is found only where an alias or a path leads ([decision 033](033-native-modules-are-required-through-luau-aliases.md)). The accepted cost becomes: a different library with the same file name, placed where the project's alias or path leads, loads without asking.

## Related

- Story: [Use a native module](../stories/010-use-a-native-module.md)
- Decision: [Local Luau files need no permission; native libraries do](005-trust-local-luau-files-but-not-native-libraries.md)
