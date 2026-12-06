# 2026-12-06 · Is Lute's published binary a fair reference?

Local evidence: Docker Desktop on Apple silicon (aarch64 Linux VM), containers pinned to CPUs `0,1` with 2 GiB, not a GitHub reference.

**No.** The published Lute v1.0.0 for Linux on aarch64 (the GitHub release asset `lute-linux-aarch64.zip`, and so the `linux/arm64` variant of `ghcr.io/luau-lang/lute:bin-1.0.0`) is an unoptimised build with Luau's assertions compiled in. That is not what Lute's build intends: the release workflow asks for `--config release`, and a CMake quirk in the arm64 job throws the build type away. The x86_64 Linux binary is optimised (inspected below); the x86_64, macOS and Windows jobs configure only once, so the quirk does not reach them. The 3.5x interpreter gap that made neoc look faster came from this binary, not from Lute. The harness now builds Lute v1.0.0 from its tag as a proper release and measures neoc against that.

## How the published binary is built

- [`release-common.yml`](https://github.com/luau-lang/lute/blob/v1.0.0/.github/workflows/release-common.yml) builds `Lute.CLI` with `config: release` on `ubuntu-22.04` (x86_64), `ubuntu-22.04-arm` (aarch64, `use-bootstrap: true`), `macos-latest` and `windows-latest`; Linux jobs pass `--c-compiler clang --cxx-compiler clang++`. Lute's `docker.yml` (on `primary`, added after v1.0.0) only downloads the release zip into a `scratch` image (`docker/bin.dockerfile`), so the image's binary is the release asset.
- `tools/luthier.luau configure --config release` runs `cmake -G=Ninja -B build/release -DCMAKE_BUILD_TYPE=Release …`. The CMake files add no LTO and do not define `LUAU_ENABLE_ASSERT`; Release gives `-O3 -DNDEBUG`, and with `NDEBUG` Luau's `LUAU_ASSERT` compiles to nothing.
- **The arm64 job configures `build/release` twice.** `tools/bootstrap.sh` builds a Debug `lute0`, then runs `lute0 luthier configure --config release --clean lute` with the default compiler (`c++`). The action then configures the same directory with `--c-compiler clang --cxx-compiler clang++`. CMake sees the compiler change, deletes the cache ("You have changed variables that require your cache to be deleted") and re-runs without the other `-D` values, leaving `CMAKE_BUILD_TYPE` empty. Every file then compiles with no `-O` and no `-DNDEBUG`. Replaying the two configures in `ubuntu:22.04` with the v1.0.0 sources reproduces it: after step 1 the cache says `CMAKE_BUILD_TYPE:STRING=Release`, after step 2 `CMAKE_BUILD_TYPE:STRING=` and `lvmexecute.cpp` compiles as `clang++ … -std=gnu++17 -Wall … -fno-math-errno` (no `-O3`, no `-DNDEBUG`). The x86_64 job uses a Lute from foreman, configures once and keeps Release.
- The binary itself agrees. Same compiler as the release (`Ubuntu clang version 14.0.0-1ubuntu1.1` in its DWARF), `DW_AT_comp_dir` `build/release`, debug information only from BoringSSL (which adds `-g` itself), not stripped.

| Binary (aarch64 unless named) | `.text` | `luau_execute` | Instructions in it | Stack-slot loads/stores | Luau assertion strings |
| --- | ---: | ---: | ---: | ---: | ---: |
| published `bin-1.0.0` | 9.6 MiB | 110.2 KiB | 28,211 | 6,987 (25%) | 36 |
| the workflow replayed (two configures, as above) | 9.6 MiB | 110.2 KiB, the same size to the byte | | | 36 |
| built from the tag, Release, clang 14, one configure | 5.7 MiB | 20.3 KiB | 5,190 | 134 (3%) | 1 |
| published `bin-1.0.0`, x86_64 | 6.4 MiB | 25.1 KiB | | | 1 |

`luau_execute` is Luau's interpreter loop (`_ZL12luau_executeILb0EEvP9lua_State`); "stack-slot loads/stores" counts instructions addressing `[sp]` or `[x29]`, the signature of `-O0` code; assertion strings are texts such as `unsigned(pc - cl->l.p->code) < unsigned(cl->l.p->sizecode)` that only exist when `LUAU_ASSERT` is live.

## What Lute's runtime adds per instruction or call

Nothing that costs time in these workloads, in either binary:

- Scripts compile with `optimizationLevel = 2`, `debugLevel = 2`, `typeInfoLevel = 1`, `coverageLevel = 0` (`lute/require/src/options.cpp`). Coverage is off, and debug level 2 only keeps local names.
- No interrupt or step hook is installed. `lua_callbacks(L)->interrupt` is set only by the sampling profiler, and only under `lute run --profile` (`lute/cli/src/profiler.cpp`); there is no debugger or single-step mode in v1.0.0.
- `Luau::CodeGen::create(L)` runs on every state, but `getCodegenEnabled()` returns a hard-wired `false`, so nothing is compiled to native code: Lute runs interpreted.
- The main chunk runs in a `lua_newthread` with `luaL_sandboxthread` (a read-only global proxy with `safeenv`, so builtin fast calls and import caching stay on). The scheduler (`Runtime::runOnce`, `lute/runtime/src/runtime.cpp`) only acts at a yield or `uv_run`; a script that does not yield never returns to it.

So the slowness is not a runtime cost Lute users accept everywhere: a Lute user on Linux aarch64 who installs the release pays for the build mistake; one who builds from source, or runs the x86_64 binary, does not.

## Quiet paired check: neoc against the published binary (step 1)

One container, CPUs `0,1`, `investigate.py` alternating the two binaries, 11 rounds, each sample one run of the whole loop timed by the script. Probes: [`loop_numeric.luau`](../workloads/loop_numeric.luau) (5e7 iterations of `s = s + i * x - (s // 7)` on locals) and [`loop_tables.luau`](../workloads/loop_tables.luau) (200 rounds of 10,000 records: `table.insert`, field reads and writes, a string-keyed map).

The machine was not quiet and could not be made so. In Docker only the DarkSpark stack (`darkspark-node-a/b/c-1`, `darkspark-bucket-1`, together about 4% CPU, left alone as the handover requires) and `vos-dns` (0%) were running, but the macOS host carried other sessions' work: load averages of 16 to 75 on 10 cores during these runs (a `cargo test` binary, editor helpers, `kernel_task` at 66 to 190%). Absolute times moved by 1.5 to 3x between rounds; the paired ratios held.

| Probe | neoc median (min to max, spread) | published Lute median (min to max, spread) | Lute / neoc |
| --- | ---: | ---: | ---: |
| numeric loop | 618 ms (443 to 797, 57%) | 2,059 ms (1,554 to 2,961, 68%) | 3.61 |
| numeric loop, repeat | 495 ms (424 to 1,036, 124%) | 1,588 ms (1,450 to 4,300, 180%) | 3.62 |
| table loop | 408 ms (320 to 821, 123%) | 1,007 ms (678 to 1,376, 69%) | 2.24 |
| table loop, repeat | 335 ms (288 to 1,311, 305%) | 814 ms (668 to 2,022, 166%) | 2.33 |

Spread is (max − min) / median. Reports: [first](2026-12-06-lute-reference-loops-published.json), [repeat](2026-12-06-lute-reference-loops-published-repeat.json).

## Published against built from source (step 3)

Four binaries rotated in one container, 11 rounds; ratio = median of per-round ratios to the source-built release. [Report](2026-12-06-lute-reference-loops-builds.json).

| Probe | Lute release (from source) | Lute published | Lute, workflow replayed | neoc | published / release | replayed / release | neoc / release |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| numeric loop | 818 ms | 4,195 ms | 3,958 ms | 1,000 ms | 5.11 | 4.75 | 1.22 |
| table loop | 433 ms | 1,758 ms | 1,881 ms | 742 ms | 3.96 | 4.35 | 1.72 |

The harness's workloads, three binaries rotated, 11 rounds. [Report](2026-12-06-lute-reference-workloads-builds.json).

| Workload | Lute release | Lute published | published / release |
| --- | ---: | ---: | ---: |
| `@std/json` deserialize 4 KB / 512 KB | 1.43 ms / 198 ms | 4.85 ms / 624 ms | 3.30 / 3.47 |
| `@std/json` serialize 4 KB / 512 KB | 0.86 ms / 103 ms | 3.20 ms / 334 ms | 3.70 / 3.86 |
| require 50 modules | 4.08 ms | 10.30 ms | 2.69 |
| `@lute/fs` write and read 1 KiB | 353 µs | 454 µs | 1.09 |
| `@lute/crypto` sha256 1 MiB | 689 µs | 716 µs | 1.11 |

Startup from that run is not shown: every binary ran from a bind mount of the macOS disk, which dominates process launch. The graded runs below keep the binaries inside the image and the Docker volume, as `bench.sh` does. File and hash work changes little because its time is in libuv's thread pool and BoringSSL's assembly.

## neoc against the release-built Lute (bench.sh, 11 rotated pairs)

`bench.sh` now builds Lute v1.0.0 from its tag in the image ([Dockerfile](../Dockerfile), stage `lute-release`): `luthier configure` and `build Lute.CLI --config release --c-compiler clang --cxx-compiler clang++` in `ubuntu:22.04` (clang 14, the release's compiler), every dependency pinned to its tune file's revision, and the build fails unless the cache keeps `CMAKE_BUILD_TYPE=Release`. The published binary stays in the image as `lute-published`.

| Workload | neoc | Lute release | Ratio | Repeat | Verdict | Ratio against the published binary (earlier) |
| --- | ---: | ---: | ---: | ---: | --- | ---: |
| `@std/json` deserialize, 4 KB | 1.82 ms | 852 µs | **2.22** | **2.27** | **fail** | 0.66 |
| `@std/json` deserialize, 512 KB | 244 ms | 107 ms | **2.37** | **2.00** | **fail** | 0.67 |
| `@std/json` serialize, 4 KB | 1.04 ms | 475 µs | **2.13** | **2.19** | **fail** | 0.55 |
| `@std/json` serialize, 512 KB | 123 ms | 57.9 ms | **2.16** | **2.20** | **fail** | 0.61 |
| require 50 modules by path | 1.48 ms | 2.48 ms | 0.63 | 0.62 | pass | 0.27 |
| process startup, empty script | 2.90 ms | 1.39 ms | **2.15** | **2.10** | **fail** | 1.78 |
| `@lute/fs` write and read back 1 KiB | 8.9 µs | 200 µs | 0.04 | 0.04 | pass | 0.04 |
| `@lute/crypto` sha256, 1 MiB | 574 µs | 502 µs | 1.08 | 1.04 | pass | 1.09 |

Reports: [run](2026-12-06-lute-release-baseline.json), [repeat](2026-12-06-lute-release-baseline-repeat.json).

## A lead on neoc's side: Luau's assertions are live in neoc too

The same check on neoc's binary finds 22 Luau assertion strings from the interpreter (`unsigned(pc - L->ci->p->code) < unsigned(L->ci->p->sizecode)` and others): `luau0-src` builds Luau through the `cc` crate, which never defines `NDEBUG`, and Luau's `LUAU_ASSERT` is live unless `NDEBUG` is defined. `luau0-src` reads `LUAU_CXXFLAGS`, so a build with `LUAU_CXXFLAGS=-DNDEBUG` removes them without a code change (0 strings). Measured against the release-built Lute, 11 rotated rounds ([report](2026-12-06-neoc-luau-ndebug.json)):

| Workload | neoc / Lute release | neoc with `-DNDEBUG` / Lute release |
| --- | ---: | ---: |
| numeric loop | 1.30 | 1.10 |
| table loop | 1.86 | 1.50 |
| `@std/json` deserialize 4 KB / 512 KB | 1.93 / 2.32 | 1.73 / 1.72 |
| `@std/json` serialize 4 KB | 2.19 | 1.68 |
| require 50 modules | 0.57 | 0.55 |

It recovers 15 to 30% but not the gate. The remaining gap is unexplained here; candidates are the compiler (neoc's Luau is built by GCC 14 through `cc`, Lute's by clang 14), the script optimisation level (mlua compiles at `optimizationLevel` 1 by default, Lute at 2) and the difference between Luau 0.716 and 0.740. Nothing in neoc was changed for this reading.

## Conclusion

- The published linux-aarch64 binary is what a Lute user on Linux arm64 downloads, but it is not built as Lute intends: its Release configuration is lost by a double configure, so it runs Luau at `-O0` with assertions. It is not a fair reference, and the earlier verdicts against it overstated neoc.
- The harness's reference is now Lute v1.0.0 built from its tag as a release, which matches its published x86_64 binary and what the release workflow asks for. This stays within [decision 026](../../../requirements/decisions/026-lute-is-neocs-reference.md) (Lute, pinned at v1.0.0); the decision does not name the published binary.
- Against it, neoc **fails** `@std/json` (2.0 to 2.4x) and startup (2.1x), and passes require (0.62), `@lute/fs` (0.04) and `@lute/crypto` (1.04 to 1.08). Plain Luau is slower on neoc too (1.2 to 1.9x on the probes).
- Worth reporting upstream: the arm64 release job should configure once (or pass the compilers to bootstrap), or the bootstrap should use a different build directory.
