---
type: story
importance: "Must have"
---

# Use Lute's JSON library unchanged

As a Lute user, I want `require("@std/json")` to give me Lute's own JSON library on neoc, so that my JSON code behaves exactly as it does on Lute.

## Acceptance criteria

- `require("@std/json")` returns Lute's `@std/json`, from Lute's own source at the pinned release, embedded in neoc.
- `json.serialize(json.deserialize(text))` gives the text Lute's own serializer writes at the pinned release, `json.null` stands for JSON null, and `json.object` keeps an empty object an object.
- A script's `require("./other")` and `require("../lib/other")` resolve against the requiring file, as in Lute.

**Status today:** met 1, 2, 3, checked by [the feature](../../features/031-use-lutes-json-library-unchanged.feature). Lute is pinned at v1.0.0 (`crates/neoc-vm-lute/lute`).

## Notes

Slice 1 of [Run my Lute project on neoc unchanged](030-run-my-lute-project-unchanged.md). `@std/json` is pure Luau, so it needs no native module and no grant. Two built-ins it needs came back to the sandbox: `newproxy` and `utf8` ([story 001](001-run-with-only-allowed-modules.md)). A path cannot climb above the folder a script runs in; Lute resolves from the file's absolute path and would let it. Lute's own `tests/std/json.test.luau` also needs `@std/fs`, `@std/path` and a test runner, so it is a later slice.

## Related

- Decision: [Resolve modules by Luau's require-by-string rules](../decisions/027-resolve-modules-by-luau-require-by-string.md)
- Decision: [Run Lute's own Luau library unchanged](../decisions/028-run-lutes-own-luau-library-unchanged.md)
