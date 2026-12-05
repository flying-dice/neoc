# What a warm neoc call costs

The public module benchmarks repeatedly call a binding from Luau and validate its result. They exclude process startup, fixture setup and warmup. Here are three examples from optimized builds on an Apple M5. The percentage is the median paired reduction in time for that operation.

| Operation | Time saved | What the input exercises |
| --- | ---: | --- |
| Read an entry from an open ZIP | 52.0% | Repeated reads reuse the parsed archive directory. |
| Decode a URL with no percent escapes | 68.3% | Plain text takes a fast path. The escaped-input guard improved about 1%. |
| Fetch rows from SQLite | 26.2% | Returning rows includes the cost of constructing Luau tables. |

Pick a fixture whose input resembles yours. An application that opens a fresh ZIP for each read, for example, cannot amortize directory parsing across those reads. To estimate your script’s wall time, include its startup, I/O and frequency of calls in a separate measurement.

[Journal: where time went](log/2026-12-04-time-at-the-runtime-boundary.md) · [All workload definitions, controls and paired samples](../../crates/neoc/benchmarks/modules/results/module-tuning-20261204-sol.md)

## Selecting fields from an upstream response

On a GitHub-hosted Linux runner, neoc fetched a 512-row JSON response and read two fields in **0.580 ms** per warm call using `response:json_fields()`. Fetching and decoding the whole response before reading those fields took **0.960 ms**. Tuned OpenResty with `resty.http` and CJSON took about **0.70 ms** in both comparisons. If an endpoint only needs a few top-level fields, include the selective read when benchmarking it. [Workload and results](log/2026-12-04-github-library-baseline.md)

The matrix covers 90 operations across all 60 registered libraries. Seventy-five have a verified OpenResty counterpart. Each paired result records seven alternating trials, checked outputs and the input fixture. The remaining 15 operations retain neoc timings. Each row links the OpenResty API or researched alternative and explains differences that affect the comparison. Separate CLI measurements include launcher and VM startup. [Library timing matrix](../../crates/neocloud/benchmarks/features/references/libraries.csv) · [Raw library pairs](../../crates/neocloud/benchmarks/features/references/modules.json) · [Cold CLI reference](../../crates/neocloud/benchmarks/features/references/cli.json) · [Reproduction instructions](../../crates/neoc/benchmarks/openresty/README.md)

For permission prompts, embedding or native-module builds, use the corresponding feature timing. The matrix identifies the exact acceptance test and which part of it has a matching OpenResty workload. [Feature coverage matrix](../../crates/neocloud/benchmarks/features/references/coverage.csv)
