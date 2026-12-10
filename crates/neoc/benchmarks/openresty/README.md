# neoc library performance against OpenResty

The matrix covers 66 operations across 45 registered neoc modules. For 61 operations in 41 modules, a native OpenResty or LuaJIT API or a published module performs the same user task. Each row names the API and links to its upstream documentation. Of those 61 operations, 44 match the tested feature and 17 have documented differences. Five workloads run on neoc alone. One checks the exact YAML bytes of a configuration with sorted keys. LYAML does not guarantee that order, and this workload awaits its first hosted measurement. [Workload manifest](module_cases.json) · [Feature and performance verdicts](../../../neocloud/benchmarks/features/references/libraries.csv)

Feature parity applies to the stated operation and input. Performance parity compares median paired cost per call. A neoc/OpenResty ratio between 0.85 and 1.15 is labeled “within 15%”. Smaller and larger values identify which runtime took less time. This band is a reporting convention. Regression checks separately test change against an accepted revision. [Built-in module catalogue](../../requirements/designs/006-built-in-module-catalogue.md) · [Standalone CLI and embedding counterparts](standalone.md)

## Run the matrix

Use Docker Compose and a Docker host with four available CPUs. The full run starts a disposable HTTP and WebSocket fixture.

```sh
bench=crates/neoc/benchmarks/openresty
output=$(mktemp -d)
scripts/lute.sh run "$bench/paired.luau" inventory
docker build --tag neoc:module-bench .
docker build --file "$bench/Dockerfile.openresty" --tag openresty:module-bench "$bench"
"$bench/with-services.sh" openresty:module-bench \
  --neoc-image neoc:module-bench --profile local-docker --out "$output/modules.json"
```

Pass one or more `--case` IDs from the manifest to select workloads. The runtimes share CPUs 0 and 1 and each have a 2 GiB limit. The fixture uses CPUs 2 and 3. Change the allocations with `--cpus` and `NEOC_BENCH_SERVICE_CPUS` and use a distinct profile when the hardware or allocation changes.

## Read and compare results

Each trial validates eight warmup calls, measures a batch and checks the final result. Fixture setup, process startup and cleanup are outside the timer. Operations such as child process launch and executable packaging include that work in their timed calls. The runner chooses the same iteration count for both sides, applies any workload limit and alternates which runtime runs first across seven pairs.

Results preserve elapsed nanoseconds, counts, order, fixture hashes, runtime identities and fixture settings. Printed medians show nanoseconds per operation. A paired cost ratio above 1 means neoc took longer for that operation. Compare against a reference from the same runner and workload set. Separately from that regression gate (and as [decided](../../requirements/decisions/024-grade-performance-against-the-openresty-reference.md)), `paired.luau check` and the hosted grading label every paired workload's cost ratio against the product's performance bounds: a warning above 1.1 and “over 1.5x” above 1.5 ([ratio_gate.luau](ratio_gate.luau); the “within 15%” label above is only a reporting band). Only a workload that a story's performance criterion names can fail on those bounds (see the [feature benchmark](../../../neocloud/benchmarks/features/README.md)); module workloads are reported until the internal-module rollout adds criteria. The regression gate allows up to 15% growth in neoc cost and the paired ratio and up to 15% OpenResty drift in either direction.

```sh
scripts/lute.sh run "$bench/paired.luau" check "$output/modules.json" /path/to/reference/modules.json
```

The compilation case compares complete standalone builds, including the external compiler used by luastatic. Worker dispatch has standalone neoc timings: OpenResty's thread pool reuses a worker VM. The HTTP client and WebSocket cases include the cost of the local fixture. For runtime startup and hosted service metrics, use the corresponding feature and service benchmarks. [Feature benchmarks](../../../neocloud/benchmarks/features/README.md) · [Hosted service benchmark](../../../neocloud/benchmarks/openresty/README.md)

Run the GitHub workflow on `main` to produce a CI reference. Inspect the successful `measure (modules)` job and its `perf-modules-<attempt>` artifact before accepting it. Local reports retain their local provenance. [Library and feature performance workflow](../../../../.github/workflows/performance-matrix.yml) · [Baseline procedure](../../../../.agents/skills/performance-baseline/SKILL.md)

GitHub can assign different CPU models to successive hosted runs. If only the host model changes, or the OpenResty control drifts beyond tolerance, the workflow rebuilds the accepted neoc commit and measures it on the candidate’s runner. Both builds run against the same OpenResty image. The report preserves the comparison with the historical reference and the repeat comparison, along with the replay’s raw samples. Changes to fixture identity, CPU allocation or the comparator require a new calibration. A slowdown confined to the candidate on a compatible runner fails directly.

The RapidJSON Lua binding builds with `-march=native`. Build the benchmark image on the host that will run it. The GitHub workflow keys its OpenResty build cache by CPU vendor, family, model, stepping and instruction flags, and keeps that target in the measurement artifact. [RapidJSON build options](https://github.com/xpol/lua-rapidjson/blob/v0.7.2/CMakeLists.txt)
