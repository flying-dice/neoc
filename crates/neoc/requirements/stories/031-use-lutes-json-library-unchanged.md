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
- `json.deserialize` and `json.serialize` of the 4 KB and 512 KB documents each take at most 1.5 times the time Lute v1.0.0 takes for the same call, on the same machine in paired trials ([the Lute benchmark](../../benchmarks/lute/README.md), workloads `json-deserialize-4k`, `json-deserialize-512k`, `json-serialize-4k`, `json-serialize-512k`); above 1.1 times the run warns ([decision 026](../decisions/026-lute-is-neocs-reference.md)). Before timing, both runtimes must give the same JSON value for each document.

**Status today:** met 1, 2, 3, checked by [the feature](../../features/031-use-lutes-json-library-unchanged.feature). Lute is pinned at v1.0.0 (`crates/neoc-vm-lute/lute`). Criterion 4 is **not met**: against a release build of Lute v1.0.0 (Docker Desktop on Apple silicon, aarch64, 2026-12-06, local evidence) the median paired neoc/Lute ratios are 2.22 and 2.37 (deserialize 4 KB, 512 KB) and 2.13 and 2.16 (serialize), 2.27, 2.00, 2.19 and 2.20 on a repeat run, above the 1.5x bound ([reference](../../benchmarks/lute/results/2026-12-06-lute-reference.md), [journal](../../../../_docs/performance/log/2026-12-06-lute-reference-release-build.md)). The first reading, which met it at 0.55 to 0.70, measured Lute's published arm64 binary, which was built without optimisation ([superseded journal entry](../../../../_docs/performance/log/2026-12-06-neoc-against-lute.md)). Performance work is parked with story 030 step 14. No GitHub reference exists for it, and the feature has no scenario reading the bench report yet.

## Notes

Slice 1 of [Run my Lute project on neoc unchanged](030-run-my-lute-project-unchanged.md). `@std/json` is pure Luau, so it needs no native module and no grant. Two built-ins it needs came back to the sandbox: `newproxy` and `utf8` ([story 001](001-run-with-only-allowed-modules.md)). A path cannot climb above the folder a script runs in; Lute resolves from the file's absolute path and would let it. `json.serialize` writes an object's members in `pairs` order, and on a 4 KB document of records two runs of Lute v1.0.0 itself wrote them in different orders (2026-12-06), so the benchmark compares the two runtimes' output as JSON values; criterion 2's exact text holds for documents whose order `pairs` does not vary. Lute's own `tests/std/json.test.luau` also needs `@std/fs`, `@std/path` and a test runner, so it is a later slice.

## Related

- Decision: [Resolve modules by Luau's require-by-string rules](../decisions/027-resolve-modules-by-luau-require-by-string.md)
- Decision: [Run Lute's own Luau library unchanged](../decisions/028-run-lutes-own-luau-library-unchanged.md)
