# What a warm neoc call costs

The public module benchmarks repeatedly call a binding from Luau and validate its result. They exclude process startup, fixture setup and warmup. Here are two examples from optimized builds on an Apple M5. The percentage is the median paired reduction in time for that operation.

| Operation | Time saved | What the input exercises |
| --- | ---: | --- |
| Read an entry from an open ZIP | 52.0% | Repeated reads reuse the parsed archive directory. |
| Decode a URL with no percent escapes | 68.3% | Plain text takes a fast path. The escaped-input guard improved about 1%. |

Pick a fixture whose input resembles yours. An application that opens a fresh ZIP for each read, for example, cannot amortize directory parsing across those reads. To estimate your script’s wall time, include its startup, I/O and frequency of calls in a separate measurement.

[Journal: where time went](log/2026-12-04-time-at-the-runtime-boundary.md) · [All workload definitions, controls and paired samples](../../crates/neoc/benchmarks/modules/results/module-tuning-20261204-sol.md)

Since 7 December 2026, `read_all` on a reader from `io.from_string` hands the reader's bytes over instead of copying them, and the reader holds nothing after: it saved 28% of the time for 56 KiB, measured as the committed change against v0.3.0 on macOS (an earlier, uncommitted build on one Linux VM saved 64%). A reader read only partly keeps its bytes until Luau collects it. `compile.bundle` copies the whole running binary, so its time grows with the size of the `neoc` that runs it. [Journal: read-all and packaging](log/2026-12-07-read-all-and-compile-costs.md)

## How close is neoc to Lute?

Since 6 December 2026, Lute v1.0.0 is neoc's performance reference: on a paired workload neoc fails above 1.5 times Lute's time and warns above 1.1 times. The same Luau script runs on both runtimes, in one Linux container, and must give the same output on both before it is timed. The reference binary is Lute v1.0.0 built from its tag as a release, the way Lute's release workflow intends. The published Linux arm64 binary is not used: it was built without optimisation by mistake and runs Luau 4 to 5 times slower. The reading is local evidence from Docker Desktop on Apple silicon (aarch64), two CPUs, 11 rotated pairs, run and repeat; there is no GitHub reference yet.

| Workload | Ratio (neoc/Lute) | Verdict |
| --- | ---: | --- |
| `@std/json` deserialize, 4 KB / 512 KB | **2.0 to 2.4** | **fail** |
| `@std/json` serialize, 4 KB / 512 KB | **2.1 to 2.2** | **fail** |
| require 50 modules by path | 0.62 | pass |
| `@lute/fs` write and read back 1 KiB | 0.04 | pass |
| `@lute/crypto` sha256 of 1 MiB | 1.04 to 1.08 | pass |
| process startup, empty script | **2.1** | **fail** |

A ratio below 1 means neoc took less time. Expect module loading and file work to run faster on neoc and hashing at about the same speed. Pure Luau work, including `@std/json`, takes about twice as long on neoc as on a release build of Lute, and each process starts about 1.5 ms later. If you compare against the Lute you installed on Linux arm64 from its v1.0.0 release, that Lute is slower than both. `task` scheduling is not measured against Lute yet. Against its own reference on the hosted runner, a spawn-and-await cost 57% more in v0.3.0 ([journal](log/2026-12-07-task-spawn-await-regression.md)); a fix since takes about a tenth of that time back, and the rest comes with how the scheduler runs each task's first slice ([where the cost came from](log/2026-12-07-task-spawn-await-culprits.md)). These readings predate native code for hot functions (below) and have not been repeated since. [Journal: the reference rebuilt as a release](log/2026-12-06-lute-reference-release-build.md) · [Earlier reading, superseded](log/2026-12-06-neoc-against-lute.md) · [Harness and raw samples](../../crates/neoc/benchmarks/lute/README.md)

## Native code for hot functions

Since 23 December 2026 neoc compiles a function to native code at its 200th call, or at its first if it has a loop and is not large. You turn nothing on, and results, errors and stack traces stay the same. On ten kinds of plain Luau work neoc took 0.37 to 0.84 times as long as before, 0.61 overall. That includes Luau's own assertions, which a release no longer checks. It is a local reading (Docker Desktop on Apple silicon, two CPUs, five alternating rounds).

- **Write the types of parameters.** `data: buffer` halved the time of a loop over a buffer.
- **Put a long loop in a function.** The main body of a large script stays interpreted: a function is only compiled before it starts.
- **Errors on many threads:** on a system with GCC 12's `libgcc` or an older one (Debian 12, Ubuntu 22.04), VMs on several threads that raise errors all the time hold each other up once native code runs. Debian 13 has no such cost.
- `NEOC_NATIVE=off` interprets everything, if you suspect native code of a fault.

[Journal: native code for hot functions](log/2026-12-23-native-code-for-hot-functions.md)

## How close is neoc to OpenResty?

OpenResty was neoc's reference until Lute replaced it on 6 December 2026; it remains NeoCloud's. These readings predate that change.

The 2026-12-04 audit, which still included the vendor modules since removed, covered 90 representative operations in 60 libraries. It found 58 feature matches, 26 partial matches and six operations without a verified equivalent. Seventeen partial matches still performed comparable end-to-end work. Twenty-five pairs call native or bundled APIs and 50 use published modules. Of these 75 pairs, **neoc was within 15% of OpenResty on nine, faster on 18 and slower on 48**. Each operation counts once, so these totals describe coverage. Your application’s mix determines its wall time. The matrix now holds 66 operations in 45 modules, 61 of them paired; its per-operation table shows those rows as pending calibration until the benchmark fixtures, trimmed after the vendor modules left, are measured again. [Per-operation feature and performance verdicts](../../crates/neocloud/benchmarks/features/references/libraries.csv) · [Measurement journal](log/2026-12-04-openresty-feature-and-cost-parity.md)

At that audit, the hosted benchmark used seven alternating trials with 2 vCPUs and 2 GiB per runtime. The cost ratio is the median of neoc time divided by OpenResty time for each pair.

| Warm operation | neoc | OpenResty | Cost ratio |
| --- | ---: | ---: | ---: |
| Fetch a 512-row JSON response and select top-level fields | 0.355 ms | 0.370 ms | 0.96× |
| Fetch the same response and decode it into Lua before selecting fields | 0.604 ms | 0.483 ms | 1.31× |

For selective reads, neoc used `response:json_fields()`. OpenResty used `resty.http` and RapidJSON’s native document and JSON Pointer API. Both validate the JSON and avoid creating a Lua table for the unused records. The full decode used OpenResty’s bundled CJSON. [Workload and upstream API](../../crates/neoc/benchmarks/openresty/cases/lib-http.lua) · [Raw samples](../../crates/neocloud/benchmarks/features/references/modules.json)

Cold CLI runs measured launch, execution and exit separately. The four neoc medians ranged from **3.77 to 3.93 ms**, compared with **12.94 to 13.50 ms** for the OpenResty `resty` launcher. Standalone grants, packaging and embedding have different levels of feature coverage. [CLI reference](../../crates/neocloud/benchmarks/features/references/cli.json) · [Standalone counterparts](../../crates/neoc/benchmarks/openresty/standalone.md) · [Acceptance coverage](../../crates/neocloud/benchmarks/features/references/coverage.csv)
