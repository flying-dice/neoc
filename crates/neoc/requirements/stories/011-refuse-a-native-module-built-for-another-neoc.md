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
- A library that cannot be read to its end is refused, never opened unchecked.
- Checking a library takes little memory, whatever its size: neoc reads the parts it needs, and does not hold a copy of the file.

**Status today:** met 1, 2, 3, 4 (the error names both ABI strings, which carry the mlua versions, and says to pin `mlua = "=<version>"` to the running neoc's), 5, 6, 7, 8 and 9 (`crates/neoc-native`). The file is read before it is opened: a library with no `neoc_module_abi` export, or whose ABI string (a literal `neoc_module::abi!()` puts in it) differs, is refused without being opened, so none of its code runs, load-time initialisers included. A file that is not an object file at all is left to the system's opening, which gives the reason.

## Notes

The check is an exact string match. Whether any older library should still load (a compatibility range) is open question 14.

## Notes (decided)

Before the first release there is no compatibility or migration obligation ([decision](../decisions/022-no-compatibility-obligations-before-the-first-release.md)).

## Related

- Design: [Native module contract](../designs/004-native-module-contract.md)
