# What a warm neoc call costs

The public module benchmarks repeatedly call a binding from Luau and validate its result. They exclude process startup, fixture setup and warmup. Here are three examples from optimized builds on an Apple M5. The percentage is the median paired reduction in time for that operation.

| Operation | Time saved | What the input exercises |
| --- | ---: | --- |
| Read an entry from an open ZIP | 52.0% | Repeated reads reuse the parsed archive directory. |
| Decode a URL with no percent escapes | 68.3% | Plain text takes a fast path. The escaped-input guard improved about 1%. |
| Fetch rows from SQLite | 26.2% | Returning rows includes the cost of constructing Luau tables. |

Pick a fixture whose input resembles yours. An application that opens a fresh ZIP for each read, for example, cannot amortize directory parsing across those reads. To estimate your script’s wall time, include its startup, I/O and frequency of calls in a separate measurement.

[Journal: where time went](log/2026-12-04-time-at-the-runtime-boundary.md) · [All workload definitions, controls and paired samples](../../crates/neoc/benchmarks/modules/results/module-tuning-20261204-sol.md)
