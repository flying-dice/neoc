# First five module tuning results

Each target improved in all seven paired runs through the public Luau binding. The largest slowdown on a guard workload was 3.44% on cache replacement. The identical-binary controls stayed within 2.31% across all ten workloads. This pilot used a native Apple M5 and the optimized `profiling` build of standalone neoc. The values below describe warm calls within one process.

| Module and target | Baseline µs/call | Final µs/call | Median paired time saved | Guard and median paired time saved |
| --- | ---: | ---: | ---: | --- |
| Hex decode, 16 KiB compact input | 31.692 | 21.050 | 34.28% | Whitespace-separated hex, 13.43% |
| HTML escape, sparse markup after 512 repetitions of UTF-8 text | 13.557 | 7.702 | 43.56% | Dense markup, −0.11% |
| Text truncate, seven display columns from a 14 KiB string | 13.300 | 6.032 | 55.30% | Entire mixed-width string fits, −1.26% |
| Unicode NFC normalization, 13.5 KiB ASCII | 106.760 | 3.180 | 97.00% | Decomposed accents requiring composition, 0.03% |
| Cache length, 4,096 entries without expiry | 6.419 | 0.208 | 96.89% | Replace and read an entry with a TTL, −3.44% |

The two time columns are medians of individual samples. The percentage is the median of the within-pair changes, so it can differ from the ratio between columns. Each process warms the binding and checks its result. The timed loop excludes startup, fixture construction and output checks. [Fixtures](../../cases) · [Control samples](control.json) · [Final paired samples and build identities](comparison.json)

## Profile observations and decisions

- **Hex.** The baseline CPU profile included construction of a vector of input offsets and digits. Compact input now goes straight to the decoder. For spaced input the decoder compacts bytes once and reconstructs a source offset only for an invalid character.
- **HTML.** The escape loop was the hottest sampled function. Copying every literal run helped sparse input but increased dense escape time by 156%. The final change copies the initial literal prefix and uses the original character loop for the rest. Both candidates used the same fixtures. [Rejected first pass](first-pass.json)
- **Text.** The sampled stacks included truncation and Unicode display-width lookups. Checking a short prefix first lets truncation skip the rest once that prefix exceeds the budget. Zero-width marks can require scanning further.
- **Unicode.** The profile showed Unicode decomposition and combining-class lookup on ASCII. ASCII already satisfies all four normalization forms. The binding returns its input directly in that case.
- **Cache.** Most samples in the baseline length workload were in the collection of expired keys. The cache tracks the earliest possible expiry and sweeps when that deadline arrives. A deterministic test covers replacing the earliest entry and later expiring a different one.

All five module test suites, their Clippy checks and the cross-module VM suite passed. The workspace gate stopped on existing formatting differences beginning in `crates/neoc/src/compile.rs`. The next module assignment uses the [repository skill](../../../../../../.agents/skills/tune-neoc-module/SKILL.md).
