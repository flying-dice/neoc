# What a warm neoc call costs

The public module benchmarks repeatedly call a binding from Luau and validate its result. They exclude process startup, fixture setup and warmup. Here are two examples from optimized builds on an Apple M5. The percentage is the median paired reduction in time for that operation.

| Operation | Time saved | What the input exercises |
| --- | ---: | --- |
| Read an entry from an open ZIP | 52.0% | Repeated reads reuse the parsed archive directory. |
| Decode a URL with no percent escapes | 68.3% | Plain text takes a fast path. The escaped-input guard improved about 1%. |

Pick a fixture whose input resembles yours. An application that opens a fresh ZIP for each read, for example, cannot amortize directory parsing across those reads. To estimate your script’s wall time, include its startup, I/O and frequency of calls in a separate measurement.

[Journal: where time went](log/2026-12-04-time-at-the-runtime-boundary.md) · [All workload definitions, controls and paired samples](../../crates/neoc/benchmarks/modules/results/module-tuning-20261204-sol.md)

## How close is neoc to OpenResty?

The 2026-12-04 audit, which still included the vendor modules since removed, covered 90 representative operations in 60 libraries. It found 58 feature matches, 26 partial matches and six operations without a verified equivalent. Seventeen partial matches still performed comparable end-to-end work. Twenty-five pairs call native or bundled APIs and 50 use published modules. Of these 75 pairs, **neoc was within 15% of OpenResty on nine, faster on 18 and slower on 48**. Each operation counts once, so these totals describe coverage. Your application’s mix determines its wall time. The matrix now holds 65 operations in 44 modules, 61 of them paired; its per-operation table shows those rows as pending calibration until the benchmark fixtures, trimmed after the vendor modules left, are measured again. [Per-operation feature and performance verdicts](../../crates/neocloud/benchmarks/features/references/libraries.csv) · [Measurement journal](log/2026-12-04-openresty-feature-and-cost-parity.md)

At that audit, the hosted benchmark used seven alternating trials with 2 vCPUs and 2 GiB per runtime. The cost ratio is the median of neoc time divided by OpenResty time for each pair.

| Warm operation | neoc | OpenResty | Cost ratio |
| --- | ---: | ---: | ---: |
| Fetch a 512-row JSON response and select top-level fields | 0.355 ms | 0.370 ms | 0.96× |
| Fetch the same response and decode it into Lua before selecting fields | 0.604 ms | 0.483 ms | 1.31× |

For selective reads, neoc used `response:json_fields()`. OpenResty used `resty.http` and RapidJSON’s native document and JSON Pointer API. Both validate the JSON and avoid creating a Lua table for the unused records. The full decode used OpenResty’s bundled CJSON. [Workload and upstream API](../../crates/neoc/benchmarks/openresty/cases/lib-http.lua) · [Raw samples](../../crates/neocloud/benchmarks/features/references/modules.json)

Cold CLI runs measured launch, execution and exit separately. The four neoc medians ranged from **3.77 to 3.93 ms**, compared with **12.94 to 13.50 ms** for the OpenResty `resty` launcher. Standalone grants, packaging and embedding have different levels of feature coverage. [CLI reference](../../crates/neocloud/benchmarks/features/references/cli.json) · [Standalone counterparts](../../crates/neoc/benchmarks/openresty/standalone.md) · [Acceptance coverage](../../crates/neocloud/benchmarks/features/references/coverage.csv)
