# neoc module tuning

The sixteen vendor modules this run also measured have since left neoc (2026-12-06, [design 007](../../../requirements/designs/007-vendored-native-plugins.md)); their rows and reports are in the repository history at [`fe43a9cb`](https://github.com/flying-dice/neoc/tree/fe43a9cb/crates/neoc/benchmarks/modules/results). This run covers 55 modules. 54 had a stable identical-binary control, 55 have recorded CPU weights, 27 have a first-candidate comparison and 54 have a final-build comparison. The final source includes 16 module changes.

## Builds and measurement

Work began at `3363f5ff`. Measurement ran on Apple M5 (macOS-27.0.1-arm64-arm-64bit) with the optimized neoc profiling build.

| Snapshot | Source commit | Binary SHA-256 |
| --- | --- | --- |
| Measured baseline | `36c3f090739473fcb8f5a4eccd7c4ee69baebf61` | `98d198ab55027651e21655ad0b6d31089e0ef818f54516211326352b67081610` |
| First candidate | `d71c35183da0c5869e1bb31ed002a15561107d36` | `c7f5e2c3cfbfd7f4387b7bb1080485abf77e9244d7fb9979a0b1df0b675450f0` |
| Final after decisions, first integrated 16-change binary | `5affbc33147b83f3979dd5883adb270a4848a2fb` | `53182791c8c3dac30f2b6199efa4947a55b7c2bc07043e2cd795b6b219bc7f68` |
| Verified, with Hyper concurrent initialization and ACP fixture teardown fixes | `d4b9728fce72400d1e2dd2ffeb74ae502367af02` | `8948fb06f9a4138bbbc66648dd44a750faa17dd3d8ff0d25aa0374378b1ae125` |

The verified snapshot contains the integrated changes plus the Hyper concurrent-initialization fix and the ACP benchmark fixture teardown fix. Hyper and ACP were the only workloads rerun against that snapshot. Their first integrated measurements are archived alongside the reruns. The remaining comparisons are attributed to the first integrated snapshot.

Each comparison ran the public Luau fixture on both binaries in seven alternating pairs with tracing exports disabled. The timed loop runs after startup, fixture setup and warmup. A stable control stays within 5% for every workload. A candidate passes at a median paired target reduction of at least 5%, six or more faster target pairs, and no guard over 5% slower. Positive percentages are time saved.

The measurements cover warm CLI workloads on this host. Some fixtures deliberately exercise a typed failure or an offline path. Local services, OS operations and process launches include their waits. Service throughput, tail latency and cross-host performance require separate measurements.

The public API assessment covers Luau bindings. The unpublished Rust return types changed for collections Map.get, env.vars, SQLite rows and TOML decode. Repository search found no direct Rust callers of those functions.

### Docker images used by local service workloads

| Image tag | Digest |
| --- | --- |
| `alpine:3.20` | `sha256:d9e853e87e55526f6b2917df91a2115c36dd7c696a35be12163d44e6e2a4b6bc` |
| `postgres:17-alpine` | `sha256:f9cf3e1f0066f0eb0c48707d864f0ac5941e9ff454a072077d97a4d278d07d73` |
| `mysql:8.4` | `sha256:43bd9764df60666fb2ba2cf8217dd17b3d2414c150005d2fdd07a0cd73d3b7f5` |

## Module index

| Module | Source decision | First candidate | Final comparison |
| --- | --- | --- | --- |
| [lib:archive](lib-archive-20261204-sol/report.md) | Shipped change | keep, +52.85% (7/7), guard +16.93% | keep, +52.03% (7/7), guard +17.01% |
| [lib:args](lib-args-20261204-sol/report.md) | Original source | — | review, +0.70% (4/7), guard +0.92% |
| [lib:base64](lib-base64-20261204-sol/report.md) | Shipped change | keep, +25.58% (7/7), guard -4.34% | keep, +24.34% (7/7), guard -1.92% |
| [lib:chrono](lib-chrono-20261204-sol/report.md) | Original source | review, +2.97% (5/7), guard -2.17% | review, -1.01% (3/7), guard +0.41% |
| [lib:compile](lib-compile-20261204-sol/report.md) | Original source | — | review, -0.67% (2/7), guard -2.57% |
| [lib:compress](lib-compress-20261204-sol/report.md) | Original source | review, +2.98% (5/7), guard +0.13% | review, -1.39% (2/7), guard -2.74% |
| [lib:crypto](lib-crypto-20261204-sol/report.md) | Original source | review, +5.37% (5/7), guard -1.96% | review, +0.51% (4/7), guard -0.25% |
| [lib:csv](lib-csv-20261204-sol/report.md) | Original source | review, +1.52% (6/7), guard +3.09% | review, -2.98% (2/7), guard +0.33% |
| [lib:diff](lib-diff-20261204-sol/report.md) | Shipped change | keep, +8.89% (6/7), guard +0.49% | keep, +12.28% (7/7), guard -4.23% |
| [lib:glob](lib-glob-20261204-sol/report.md) | Shipped change | keep, +16.08% (7/7), guard +19.00% | keep, +14.60% (7/7), guard +19.06% |
| [lib:hash](lib-hash-20261204-sol/report.md) | Original source | review, +0.37% (4/7), guard +0.37% | review, -0.56% (3/7), guard +0.13% |
| [lib:hmac](lib-hmac-20261204-sol/report.md) | Original source | review, -1.11% (3/7), guard +2.60% | review, -2.47% (0/7), guard -1.60% |
| [lib:http](lib-http-20261204-sol/report.md) | Original source | — | review, -1.92% (3/7), guard -7.43% |
| [lib:ini](lib-ini-20261204-sol/report.md) | Shipped change | keep, +8.46% (7/7), guard +2.43% | keep, +9.54% (7/7), guard +1.34% |
| [lib:json](lib-json-20261204-sol/report.md) | Original source | review, +1.81% (6/7), guard +0.49% | review, -0.02% (3/7), guard -1.87% |
| [lib:log](lib-log-20261204-sol/report.md) | Original source | — | review, +2.06% (5/7), guard -4.62% |
| [lib:mime](lib-mime-20261204-sol/report.md) | Original source | review, -2.05% (2/7), guard -3.40% | review, +0.97% (4/7), guard -2.69% |
| [lib:pkey](lib-pkey-20261204-sol/report.md) | Original source | — | review, +0.56% (4/7), guard +0.05% |
| [lib:random](lib-random-20261204-sol/report.md) | Shipped change | keep, +61.43% (7/7), guard +0.36% | keep, +62.54% (7/7), guard -4.04% |
| [lib:regex](lib-regex-20261204-sol/report.md) | Original source | review, +1.62% (4/7), guard -0.53% | review, +1.54% (4/7), guard -1.83% |
| [lib:semver](lib-semver-20261204-sol/report.md) | Original source | review, +0.72% (6/7), guard +1.36% | review, +1.26% (4/7), guard -3.11% |
| [lib:tempfile](lib-tempfile-20261204-sol/report.md) | Original source | — | review, +2.01% (5/7), guard +0.88% |
| [lib:template](lib-template-20261204-sol/report.md) | Shipped change | keep, +33.98% (7/7), guard +0.23% | keep, +31.85% (7/7), guard +4.16% |
| [lib:test](lib-test-20261204-sol/report.md) | Shipped change | keep, +96.54% (7/7), guard -0.35% | keep, +96.81% (7/7), guard -0.10% |
| [lib:tracing](lib-tracing-20261204-sol/report.md) | Original source | — | review, -3.24% (3/7), guard +1.22% |
| [lib:url](lib-url-20261204-sol/report.md) | Shipped change | keep, +68.42% (7/7), guard -0.08% | keep, +68.31% (7/7), guard +1.04% |
| [lib:vcr](lib-vcr-20261204-sol/report.md) | Original source | — | review, +2.10% (5/7), guard +3.21% |
| [lib:websocket](lib-websocket-20261204-sol/report.md) | Original source | — | review, +4.93% (7/7), guard -0.30% |
| [std:collections](std-collections-20261204-sol/report.md) | Shipped change | keep, +24.87% (7/7), guard +0.66% | keep, +26.34% (7/7), guard -2.39% |
| [std:env](std-env-20261204-sol/report.md) | Shipped change | keep, +38.30% (7/7), guard -1.93% | keep, +37.53% (7/7), guard -0.48% |
| [std:fs](std-fs-20261204-sol/report.md) | Original source | — | review, +0.30% (4/7), guard +0.63% |
| [std:io](std-io-20261204-sol/report.md) | Original source | — | review, +0.95% (5/7), guard +0.64% |
| [std:net](std-net-20261204-sol/report.md) | Shipped change | keep, +33.59% (7/7), guard -2.12% | keep, +35.99% (7/7), guard +2.18% |
| [std:path](std-path-20261204-sol/report.md) | Original source | — | review, -2.33% (0/7), guard +0.85% |
| [std:process](std-process-20261204-sol/report.md) | Original source | — | review, -6.26% (1/7), guard -1.67% |
| [std:task](std-task-20261204-sol/report.md) | Original source | — | review, +4.47% (4/7), guard +0.85% |
| [std:thread](std-thread-20261204-sol/report.md) | Original source | — | review, +0.05% (4/7), guard +4.18% |
| [std:time](std-time-20261204-sol/report.md) | Original source | — | review, -1.42% (2/7), guard +0.31% |
| [std:workers](std-workers-20261204-sol/report.md) | Original source | — | review, -1.31% (1/7), guard +0.18% |

The source decision follows the recorded shipped module list. The first and final comparison columns show the benchmark gates for those binaries. A gate on a module with original source may reflect shared implementation changes or measurement variation.

## Unchanged-source rechecks

4 modules with original source were rechecked against the first integrated binary after a workload recorded a slowdown greater than 5%. The rows show workloads that crossed that threshold in either pass.

| Module and evidence | Workload | First integrated measurement | Recheck | Repeated slowdown over 5% |
| --- | --- | ---: | ---: | --- |
| [lib:http](lib-http-20261204-sol/final-recheck.json) | fetch-loopback-response-headers | -7.43% | -4.43% | No |
| [std:process](std-process-20261204-sol/final-recheck.json) | spawn-read-pipe-and-wait | -6.26% | +1.30% | No |

All 4 rechecks cleared the 5% slowdown threshold.

## CPU observations and workload scope

The CPU shares use Samply's recorded thread CPU-time deltas across the sampled process threads. Exclusive shares attribute time to the leaf frame. Inclusive shares overlap when functions share a stack. The public-workload timing and the CPU profile come from separate runs.

- **lib:archive**. The ZIP central-header parser and archive constructor took 26 and 23 samples. Inserting the parsed entries into the index took another 11 samples. [Workload and evidence](lib-archive-20261204-sol/report.md)
- **lib:args**. The profile distributes work among moving/copying argument data, Luau table conversion, UTF-8 checks and formatting in a normal clap parse. [Workload and evidence](lib-args-20261204-sol/report.md)
- **lib:base64**. The scalar base64 internal_decode frame owned 101 leaf samples, compared with 55 for Luau string creation and 7 for memmove. [Workload and evidence](lib-base64-20261204-sol/report.md)
- **lib:chrono**. Jiff formatting accounted for 12 printer and 3 format_with_config samples. Its initial capacity equals the format length, even when fields like month and offset expand. [Workload and evidence](lib-chrono-20261204-sol/report.md)
- **lib:compile**. Reading the running executable dominated the target CPU leaves (140 read samples). [Workload and evidence](lib-compile-20261204-sol/report.md)
- **lib:compress**. Luau output creation (72), miniz transfer (56) and memcpy/memmove (23) dominated the gzip decode profile. [Workload and evidence](lib-compress-20261204-sol/report.md)
- **lib:crypto**. Luau output creation (76), AES CTR (32), Polyval (32) and memmove (14) dominated. The aead convenience method copies an already-owned ciphertext before invoking the in-place implementation. [Workload and evidence](lib-crypto-20261204-sol/report.md)
- **lib:csv**. The profile principally visits Lua table construction (14 for push_value plus resize/raw_set) and csv_core read_record (10). Boolean coercion in that record path allocates a lowercase string for every row. [Workload and evidence](lib-csv-20261204-sol/report.md)
- **lib:diff**. Luau string creation (42), memory moves (29), UTF-8 validation (13) and comparison (8) dominate. The wrapper reconstructs an entire temporary copy of the original before it checks equality. [Workload and evidence](lib-diff-20261204-sol/report.md)
- **lib:glob**. The visible target profile had 16 leaf samples in memchr and 10 in the per-result dotfile filter. The filter repeatedly split the same path even though its hidden-component status is constant. [Workload and evidence](lib-glob-20261204-sol/report.md)
- **lib:hash**. The short SHA-256 sample showed 6 leaf memmove hits alongside 5 SHA-256 compression samples. The one-shot wrapper builds the same large state enum as the streaming binding and clones its active variant before finalization. [Workload and evidence](lib-hash-20261204-sol/report.md)
- **lib:hmac**. SHA-256 hardware compression took 21 samples. The module also spent time in State drop glue (4), State.digest (3), and Bytes argument conversion (3). [Workload and evidence](lib-hmac-20261204-sol/report.md)
- **lib:http**. The target profile shows loopback wait/receive, UTF-8 validation, and the custom JSON discard visitor in selected-field parsing. [Workload and evidence](lib-http-20261204-sol/report.md)
- **lib:ini**. The profile includes rust-ini parse_str_until (11), module parse (7), Vec reserve (5), and memory moves (4). Normalization currently builds a temporary escaped String for each section/key/value and formats it into the final input. [Workload and evidence](lib-ini-20261204-sol/report.md)
- **lib:json**. Capturing the Luau path list accounted for 20 leaf samples across the iterator and list conversion, plus 7 memmove and 3 Vec growth samples. [Workload and evidence](lib-json-20261204-sol/report.md)
- **lib:log**. CPU samples for a filtered call include mlua raw table iteration, UTF-8 validation and collecting/sorting typed field pairs before the log level filter. [Workload and evidence](lib-log-20261204-sol/report.md)
- **lib:mime**. The preferred-extension workload includes 8 memmove and 5 allocator samples. The binding owns the preference map but clones a matching value before immediately dropping the map. [Workload and evidence](lib-mime-20261204-sol/report.md)
- **lib:pkey**. The Ed25519 signing profile is dominated by Dalek field multiplication (73), repeated squaring (34), and constant-time conditional assignment (33). [Workload and evidence](lib-pkey-20261204-sol/report.md)
- **lib:random**. getentropy accounted for 150 leaf samples and SmallDraws.below for 11. Four bytes were drawn per character even when a byte spans the entire alphabet. [Workload and evidence](lib-random-20261204-sol/report.md)
- **lib:regex**. Dense named capture output is dominated by Lua table operations, string creation and copying. Each named capture additionally looks its group up by name even though enumeration provides the group index. [Workload and evidence](lib-regex-20261204-sol/report.md)
- **lib:semver**. The bounded regex backtracker led with 22 leaf samples, and the hybrid search accounted for another 11. The convenience capture method allocates capture storage each call. [Workload and evidence](lib-semver-20261204-sol/report.md)
- **lib:tempfile**. Creation and cleanup are syscall-dominated, with 113 open, 57 unlink and nine close CPU leaf samples. [Workload and evidence](lib-tempfile-20261204-sol/report.md)
- **lib:template**. Pest parser call-limit checks (11) and string matching (7) were the largest target-specific frames. The same one-off AST is compiled on every call despite already having a fixed Tera slot. [Workload and evidence](lib-template-20261204-sol/report.md)
- **lib:test**. The profile shows 95 memcmp leaves and 52 Matcher::toContain leaves from comparing a candidate byte window at each offset. [Workload and evidence](lib-test-20261204-sol/report.md)
- **lib:tracing**. With exports disabled, samples are spread across timing, Lua iteration and field conversion; there are no recorded export or sink costs. [Workload and evidence](lib-tracing-20261204-sol/report.md)
- **lib:url**. PercentDecode.if_any owned 116 leaf samples on the unescaped input. Luau string creation accounted for 39. [Workload and evidence](lib-url-20261204-sol/report.md)
- **lib:vcr**. Opening and reading the replay file cost 62 open and 16 read leaf samples. JSON parsing and normal collection followed the file I/O. [Workload and evidence](lib-vcr-20261204-sol/report.md)
- **lib:websocket**. The persistent binary echo profile was mostly waits, including 168 kevent leaves. Active samples included nine receives, seven sends and four memmoves, with no isolated binding CPU hotspot. [Workload and evidence](lib-websocket-20261204-sol/report.md)
- **std:collections**. On the active Tokio worker, 32 of 178 CPU samples had Map::get recursively cloning JSON entries, and 126 of 178 had the serde-to-Lua table converter on the stack. [Workload and evidence](std-collections-20261204-sol/report.md)
- **std:env**. CPU leaves included 19 Lua string creations and 18 Lua table key insertions; inspecting mlua-ir showed its generic map conversion starts with an empty table. [Workload and evidence](std-env-20261204-sol/report.md)
- **std:fs**. The first identical-binary control was noisy (+5.59% on the read guard). The preserved retry was stable (-0.07% target, +2.35% guard). The target profile was dominated by worker waits and filesystem syscalls, including 36 getdirentries and 23 open leaf samples. [Workload and evidence](std-fs-20261204-sol/report.md)
- **std:io**. 125 CPU leaf samples were Lua string intern/creation and 28 were in memmove. The public path returns a full Lua string. [Workload and evidence](std-io-20261204-sol/report.md)
- **std:net**. 33 CPU leaf samples ran getsockname for repeated reads of the same listener address. [Workload and evidence](std-net-20261204-sol/report.md)
- **std:path**. The top sampled native work was standard path component iteration (62 leaves), followed by byte copying (26). [Workload and evidence](std-path-20261204-sol/report.md)
- **std:process**. The native profile was dominated by waits, with 1016 condition-variable waits and 253 kevent samples across threads; process creation itself had 20 posix_spawn leaves. [Workload and evidence](std-process-20261204-sol/report.md)
- **std:task**. Samples were distributed across host timing, Luau execution, tracing span bookkeeping, GC and userdata/callback plumbing. [Workload and evidence](std-task-20261204-sol/report.md)
- **std:thread**. Stalls are visible across worker threads; active samples include Luau function loading, Lua string creation, allocations and GC on worker VM creation. [Workload and evidence](std-thread-20261204-sol/report.md)
- **std:time**. The duration parser accounted for seven named CPU leaves; host timing, Luau execution, conversion and generic bridge costs dominate the rest of the sample. [Workload and evidence](std-time-20261204-sol/report.md)
- **std:workers**. Generic timing and bridge calls dominate the acquire-only target, with no costly signal implementation frame. [Workload and evidence](std-workers-20261204-sol/report.md)

## Verification

All 16 retained module changes passed their owning crate suites with one test thread (558 passed, 1 ignored). A parallel run hit the existing wall-clock assertion in the sysinfo refresh-interval test. The serial run included that test. Scoped Clippy passed with warnings denied. The cross-module neoc-vm suite passed with strict Luau checking enabled (37 passed, 0 ignored). The generated API checks passed. All 10 benchmark-runner tests passed, including replay of archived decisions from the raw pairs.

The repository gate stopped at its first step, workspace Rust formatting. It reported existing differences in 103 files, beginning at `crates/neoc/src/compile.rs:35`. None of those files was modified by this run.

The original Hyper candidate failed its concurrent-timeout test. The per-VM pool now uses VM-local registry storage. All 61 Hyper tests passed, including overlapping first requests, app-data borrows, and isolation between VMs. The corrected loopback POST saved 57.46% median time, with its redirect guard 26.63% faster.

The ACP fixture now waits for its child process and reader to exit. Across 36 short invocations, the corrected fixture finished with clean stderr. The benchmark runner rejects a sample if a background Rust thread panics even when the process returns success. The corrected ACP guard initially measured 14.65% slower and the repeat measured 0.45% faster. No ACP source change was adopted. The workload now publishes both measurements.

The Docker container startup control exceeded the 5% noise bound twice. On the longer control the target varied by 7.38% between identical binaries, and the port-mapping guard varied by 0.82%. Both raw controls and the CPU summary are archived with the module. Scoring a change to this module still requires a stable control on an isolated runner.
