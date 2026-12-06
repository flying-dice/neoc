# 2026-12-06 · Lute's published arm64 binary is unoptimised; neoc measured against a release build

This supersedes the verdicts of [the first paired reading](2026-12-06-neoc-against-lute.md). That reading measured neoc against Lute v1.0.0's published Linux aarch64 binary, which runs Luau about 4 to 5 times slower than Lute built as its project intends. Against a release build of the same tag, neoc fails `@std/json` and startup.

## Conditions

- Docker Desktop on Apple silicon (aarch64 Linux VM), containers pinned to two CPUs with 2 GiB, 11 rotated rounds, local evidence. The macOS host was busy with other work (load averages of 16 to 75 on 10 cores), so absolute times moved by 1.5 to 3 times between rounds; the paired ratios held to within 0.1 between run and repeat.
- Lute v1.0.0 (commit `a4fbce2b`), two ways: the published `ghcr.io/luau-lang/lute:bin-1.0.0@sha256:ad4dcce9e1dd9e853cdbe702a06fe0fbf8c6c7d10909d732dab56a0893cf0acc` (`linux/arm64`), and built from the tag with Lute's `tools/luthier.luau` (`--config release`, clang 14 on `ubuntu:22.04`, the release's compiler), configured once. neoc: commit `2c2967f9`, release profile, Luau 0.740, unchanged.

## Observation

- **The published arm64 binary lost its Release configuration.** Lute's arm64 release job first runs `tools/bootstrap.sh`, which configures `build/release` as Release with the default compiler, then configures the same directory again with clang. CMake drops its cache on the compiler change and re-runs without `CMAKE_BUILD_TYPE`, so every file compiles without `-O` and without `-DNDEBUG`. Replaying the two steps reproduces a binary whose interpreter loop is the same size to the byte as the published one (110 KiB, against 20 KiB in a release build), with Luau's assertion texts compiled in and a quarter of the loop's instructions spilling to the stack. The x86_64 binary, configured once, is optimised.
- **Lute adds no per-instruction cost of its own.** Scripts compile at optimisation level 2 with coverage off; no interrupt or step hook is set unless `lute run --profile` is used; native code generation is created but never used.
- **Published against release build:** the numeric probe 5.11 times slower, the table probe 3.96, `@std/json` 3.3 to 3.9, require 2.7, `@lute/fs` 1.09 and sha256 1.11 (file and hash time sits in libuv and BoringSSL's assembly).
- **neoc against the release build** (`bench.sh`, run and repeat):

| Workload | Ratio (neoc/Lute) | Repeat | Verdict | Against the published binary |
| --- | ---: | ---: | --- | ---: |
| `@std/json` deserialize, 4 KB / 512 KB | 2.22 / 2.37 | 2.27 / 2.00 | **fail** | 0.66 / 0.67 |
| `@std/json` serialize, 4 KB / 512 KB | 2.13 / 2.16 | 2.19 / 2.20 | **fail** | 0.55 / 0.61 |
| require 50 modules by path | 0.63 | 0.62 | pass | 0.27 |
| process startup, empty script | 2.15 | 2.10 | **fail** | 1.78 |
| `@lute/fs` write and read back 1 KiB | 0.04 | 0.04 | pass | 0.04 |
| `@lute/crypto` sha256, 1 MiB | 1.08 | 1.04 | pass | 1.09 |

- **neoc's own Luau also runs with its assertions live.** mlua's `luau0-src` compiles Luau without `NDEBUG`, and Luau keeps `LUAU_ASSERT` unless `NDEBUG` is defined. A neoc built with `LUAU_CXXFLAGS=-DNDEBUG` (no code change) ran the probes and `@std/json` 15 to 30% faster, which narrows the JSON ratio to about 1.7 but does not pass it.

## Consequence

Grade neoc against Lute v1.0.0 built as a release, not against the published arm64 binary. On this machine a Lute script's JSON work takes about twice as long on neoc, and each process starts about 1.5 ms later; module loading and file work remain faster on neoc. Expect the published Lute on Linux arm64 to be slower than both until Lute fixes its release job.

## Evidence

[Investigation, build details and tables](../../../crates/neoc/benchmarks/lute/results/2026-12-06-lute-reference.md) · [bench.sh against the release build](../../../crates/neoc/benchmarks/lute/results/2026-12-06-lute-release-baseline.json) · [Repeat](../../../crates/neoc/benchmarks/lute/results/2026-12-06-lute-release-baseline-repeat.json) · [Published against release build, probes](../../../crates/neoc/benchmarks/lute/results/2026-12-06-lute-reference-loops-builds.json) · [workloads](../../../crates/neoc/benchmarks/lute/results/2026-12-06-lute-reference-workloads-builds.json) · [neoc with `NDEBUG`](../../../crates/neoc/benchmarks/lute/results/2026-12-06-neoc-luau-ndebug.json) · [Lute's release workflow at v1.0.0](https://github.com/luau-lang/lute/blob/v1.0.0/.github/workflows/release-common.yml)
