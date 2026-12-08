# neoc against Lute, paired

[Decision 026](../../requirements/decisions/026-lute-is-neocs-reference.md) makes Lute, pinned at v1.0.0, neoc's performance reference: on a paired workload neoc fails above 1.5x Lute's time and warns above 1.1x. This harness measures those workloads. It runs the **same Luau script** on both runtimes (`@std/*` is Lute's own Luau code on both), in the same Linux container on the same machine.

## Run it

Docker with at least two CPUs free; the one command, from the repository root:

```sh
crates/neoc/benchmarks/lute/bench.sh                     # writes results/local-<UTC time>.json
crates/neoc/benchmarks/lute/bench.sh out.json --pairs 5 --case json-deserialize-4k
```

It builds the bench image ([Dockerfile](Dockerfile): Lute v1.0.0 built from its tag as a release, and the Rust toolchain `rust-toolchain.toml` pins, both pinned by commit or digest), builds neoc from this checkout in a container of that image (cargo's target and home in named volumes, not on the host disk), then runs [paired.luau](paired.luau) in a second container pinned to CPUs `0,1` (`NEOC_LUTE_BENCH_CPUS`) with 2 GiB and the fixtures on a tmpfs. Containers go as they exit and the volumes at the end (`NEOC_LUTE_BENCH_KEEP_VOLUMES=1` keeps them, so a second run skips the cold build); the image stays. `scripts/lute.sh run crates/neoc/benchmarks/lute/paired.luau table <report.json>` prints a report's table again; `scripts/lute.sh run crates/neoc/benchmarks/lute/test_paired.luau` checks the harness's own logic. The first image build compiles Lute (about 15 minutes); Docker caches it after that.

### Which Lute

The reference is Lute v1.0.0 as its release workflow means to build it: `tools/luthier.luau` with `--config release` and clang 14 on Ubuntu 22.04, every dependency at its tune file's revision, configured once (the build stops if `CMAKE_BUILD_TYPE` is not `Release`). It is **not** the published `ghcr.io/luau-lang/lute:bin-1.0.0`: on aarch64 that binary is built without optimisation and with Luau's assertions, because the arm64 release job configures its build directory twice and the second configure drops the build type. It ran plain Luau 4 to 5 times slower than the release build. The published binary stays in the image as `/usr/local/bin/lute-published` for comparison. [Investigation](results/2026-12-06-lute-reference.md)

[investigate.luau](investigate.luau) rotates any number of binaries through the same checks and timings (`--runtime NAME=neoc|lute:PATH`), with two interpreter probes, [loop_numeric.luau](workloads/loop_numeric.luau) and [loop_tables.luau](workloads/loop_tables.luau), that are not graded. Keep the binaries inside the container or a Docker volume: launching one from a bind mount of the macOS disk dominates `startup-empty`.

## What it measures

[workloads.json](workloads.json) defines each workload once; the scripts are in [workloads/](workloads) and the inputs come from [fixtures.luau](fixtures.luau) (seeded, so the report's fixture digests identify them).

| Workload | What one operation is | Timed by |
| --- | --- | --- |
| `json-deserialize-4k`, `-512k` | `@std/json` `deserialize` of a 4.3 KB / 512 KB document of records (strings with escapes and non-ASCII text, numbers, nesting, `null`) | the script, warm calls |
| `json-serialize-4k`, `-512k` | `@std/json` `serialize` of that document's value | the script, warm calls |
| `require-tree-50` | the first `require("./tree/root")`: 50 small modules by path (5 groups of 9 leaves) | the script, one per process |
| `startup-empty` | a whole process running an empty script (`neoc run` / `lute run`) | the harness, launch to exit |
| `fs-small-files` | `@lute/fs`: write a 1 KiB file (open, write, close) and read it back (open, read, close) | the script, warm calls |
| `crypto-sha256-1mib` | `@lute/crypto` `digest(sha256)` of 1 MiB | the script, warm calls |
| `task-scheduling` | placeholder: parked with step 14 of [story 030](../../requirements/stories/030-run-my-lute-project-unchanged.md) (performance work is parked) | |

The method follows the [performance-baseline skill](../../../../.agents/skills/performance-baseline/SKILL.md), with the rule that this work stays local:

- **Correctness first.** Before any timing, each workload runs once in `mode=check` on both runtimes and must print the same output with a clean exit: byte-identical, or for the JSON workloads (`"compare": "json"`) the same JSON value with the same number literals, because Lute's serializer writes an object's members in `pairs` order and that order differs between two runs of Lute itself. The report records whether the text was also byte-identical. A difference is a correctness failure: that workload is reported `fail` and not timed.
- **Matched work.** One script, one input, one working directory; the script's own `os.clock` (Luau's monotonic clock, the same library on both) times warm calls after untimed warm-up calls, so process startup and setup stay outside the timer. Startup is the only workload timed from outside.
- **Paired, rotated trials.** Each round runs every workload once on each runtime; the runtime that goes first alternates by round and the workload order rotates. The ratio is neoc/Lute within a round, and the reported ratio is the **median of the paired ratios** (default 11 rounds), graded by [ratio_gate.luau](../openresty/ratio_gate.luau): pass up to 1.1, warn above 1.1, fail above 1.5. A ratio from 0.85 to 1.15 is also "within 15%", the reporting band.
- **Provenance.** The report keeps every sample, the order of each round, the fixture digests, both runtimes' versions, neoc's commit, the mlua features it was built with, the image references and the CPU. It is **local evidence** from one machine (Docker Desktop's Linux VM), not a GitHub reference: read a ratio against the machine it came from.

`neoc` runs with `NEOC_ALLOW=@lute/fs,@lute/process,@lute/crypto` (Lute has no grants); Lute ignores the variable.

## Results

Reports are in [results/](results): the reading against the release-built Lute ([run](results/2026-12-06-lute-release-baseline.json), [repeat](results/2026-12-06-lute-release-baseline-repeat.json), [why the reference changed](results/2026-12-06-lute-reference.md)); the first reading, against the published binary and superseded ([baseline](results/2026-12-06-baseline.json), [repeat](results/2026-12-06-baseline-repeat.json)); and the trial of Luau native code generation ([with `luau-jit`](results/2026-12-06-luau-jit.json), [summary, not kept](results/2026-12-06-luau-jit.md)), whose neoc-with against neoc-without comparison still holds. The latest reading and how it changed are in the [public performance guide](../../../../_docs/performance/neoc.md#how-close-is-neoc-to-lute).
