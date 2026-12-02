---
type: story
importance: "Must have"
---

# Refuse a native module built for another neoc

As a core engineer, I want neoc to refuse a library built against a different neoc and tell me how to fix it, so that a mismatch is an error message and not a crash.

## Acceptance criteria

- A library that exports `neoc_module_abi` is checked before its `luaopen_` entry runs.
- A library whose string (`neoc-module/<interface> luau/<release> mlua/<version>`) differs from the running neoc's is refused, and the error names both strings.
- The error says to rebuild against the `neoc-module` that matches this neoc.
- The error also names the `mlua` version to pin (the one in the string).
- A library that does not export `neoc_module_abi` is refused with an error that says it is not a neoc module.
- A refused library is never initialised: none of its code runs.
- A library that cannot be opened at all is refused with an error that names the file and the system's reason.

**Status today:** met 1, 2, 3, 5, 7; not met 4 (the message does not name `mlua`; the README and the generated project carry that advice, and the string itself contains it); partly met 6 (`luaopen_` never runs, but opening a shared library runs its load-time initialisers, which happens before the check: open question 16).

## Notes

The check is an exact string match. Whether any older library should still load (a compatibility range) is open question 14.

## Notes (decided)

Before the first release there is no compatibility or migration obligation ([decision](../decisions/022-no-compatibility-obligations-before-the-first-release.md)).

## Related

- Design: [Native module contract](../designs/004-native-module-contract.md)
