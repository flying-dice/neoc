# 2026-12-06 · neoc against Lute v1.0.0: first paired reading

> Its conclusion on native code is superseded by [Native code for hot functions](2026-12-23-native-code-for-hot-functions.md).

> **Superseded** by [Lute's published arm64 binary is unoptimised](2026-12-06-lute-reference-release-build.md). The Lute binary measured here was built without optimisation by mistake, so the JSON and require wins below came from that build, not from neoc. Kept as dated evidence.

Lute became neoc's performance reference on this date ([decision 026](../../../crates/neoc/requirements/decisions/026-lute-is-neocs-reference.md)): neoc fails a workload above 1.5x Lute's time and warns above 1.1x. This is the first measurement. It is **local evidence**, from one machine, not a GitHub reference.

## Conditions

- Both runtimes in one Linux container on Docker Desktop, Apple silicon (aarch64), pinned to two CPUs with 2 GiB; fixtures on a tmpfs. Other containers were running on the machine, so absolute times moved by up to 30% between runs; the paired ratios moved by at most 0.08.
- Lute: `ghcr.io/luau-lang/lute:bin-1.0.0@sha256:ad4dcce9e1dd9e853cdbe702a06fe0fbf8c6c7d10909d732dab56a0893cf0acc`, as published. neoc: release profile, built in `rust:1.100.0-trixie@sha256:e84068000361bf3d4a5ba2b7647f62893528b1eb9f847d7a23b493f5ce8ea254` from commit `e0d650af` (Luau 0.740, mlua 0.12.2, no `luau-jit`).
- The same Luau script on both: `@std/json` is Lute's own source on both runtimes. Each workload must give the same output on both before it is timed. Warm calls are timed by the script with `os.clock` after untimed warm-up calls; startup is timed from outside. 11 rounds, the runtime that goes first alternating and the workload order rotating; the ratio is the median of the per-round neoc/Lute ratios.

## Observation

| Workload | neoc | Lute | Ratio | Repeat | Verdict |
| --- | ---: | ---: | ---: | ---: | --- |
| `@std/json` deserialize, 4 KB | 2.45 ms | 3.38 ms | 0.66 | 0.70 | pass |
| `@std/json` deserialize, 512 KB | 270.8 ms | 402.0 ms | 0.67 | 0.70 | pass |
| `@std/json` serialize, 4 KB | 1.03 ms | 1.80 ms | 0.55 | 0.58 | pass |
| `@std/json` serialize, 512 KB | 122.5 ms | 201.3 ms | 0.61 | 0.64 | pass |
| require 50 modules by path (first load) | 1.63 ms | 5.86 ms | 0.27 | 0.26 | pass |
| process startup, empty script | 4.50 ms | 2.22 ms | **1.78** | **1.75** | **fail** |
| `@lute/fs` write and read back 1 KiB | 10.5 µs | 306.1 µs | 0.04 | 0.04 | pass |
| `@lute/crypto` sha256, 1 MiB | 638.3 µs | 612.2 µs | 1.09 | 1.07 | pass, near the warning |
| `task` scheduling | | | | | not measured: waits for neoc's task scheduler |

- **Startup is the one failure.** `neoc --version` alone takes 1.44 ms against Lute's 0.99 ms (loading a larger binary that exports its Luau symbols for native modules); running an empty script adds about 0.9 ms more on neoc and 0.5 ms on Lute (the engine, its libraries and the sandbox).
- **Plain Luau runs faster on neoc than on Lute's published binary.** A numeric loop took about 0.2 s on neoc and 0.7 s on Lute; the JSON ratios (0.55 to 0.70) come from the same interpreter gap, since the library is identical.
- **`@lute/fs` on Lute pays for its event loop.** Each Lute file call yields to libuv's thread pool; neoc's runs synchronously inside the call. A script that overlaps file work with other tasks would see less of this difference.
- **Lute's JSON output order varies between runs of Lute itself.** `json.serialize` writes members in `pairs` order, and two Lute runs on the same 4 KB document wrote them differently, so the check compares JSON values, not text.
- **Native code generation did not help.** With mlua's `luau-jit`, no workload got faster and startup and require got slower (1.37x and 1.43x neoc's own time), so it was not kept. Lute v1.0.0 also runs interpreted: its code generator is created but never used. [Details](../../../crates/neoc/benchmarks/lute/results/2026-12-06-luau-jit.md)

## Consequence

For JSON, module loading, file and hashing work, a Lute script should run at least as fast on neoc on this kind of machine. A workload made of many very short scripts pays about 1.3 to 2.3 ms more per process on neoc. `@lute/crypto` sha256 sits at 1.07 to 1.09, close to the 1.1 warning.

## Evidence

[Harness and the one command that runs it](../../../crates/neoc/benchmarks/lute/README.md) · [Raw paired samples](../../../crates/neoc/benchmarks/lute/results/2026-12-06-baseline.json) · [Repeat](../../../crates/neoc/benchmarks/lute/results/2026-12-06-baseline-repeat.json) · [With `luau-jit`](../../../crates/neoc/benchmarks/lute/results/2026-12-06-luau-jit.json)
