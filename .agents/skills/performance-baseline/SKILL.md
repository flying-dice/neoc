---
name: performance-baseline
description: Establish or check GitHub performance references for neoc and NeoCloud against tuned OpenResty. Use when adding a benchmarked capability, calibrating a runner, investigating a regression, or publishing baseline evidence.
---

# Establish a performance baseline

## Choose the OpenResty control

For each operation, start with its documented OpenResty, NGINX or bundled LuaJIT API. If it lacks the operation, search upstream module documentation and source for a compatible implementation. Verify the actual method and version in the benchmark image, pin the dependency, exercise a representative input and check the returned value or observable side effect. Record the provider, API, upstream link, required backend, and any material limits. A generic transport, mock store or hand-written adapter alone cannot stand in for a missing product capability.

Answer two questions independently. For feature parity, say which inputs, results and semantics match, which remain partial, or which have no verified equivalent. For performance parity, measure the same user-visible task on both sides and quote the metric, samples and direction. A partial API match can still have a comparable end-to-end operation if both paths produce the agreed result. Keep neoc-only measurements for capabilities with no qualified comparator. Recalibrate changed workloads, controls or dependency pins before publishing a new ratio.

For library cost, the reporting convention calls neoc within 15% when the median paired neoc/OpenResty ratio is between 0.85 and 1.15 inclusive. Outside the band report the faster runtime and the ratio. The band is a practical interpretation, independent of the historical regression gate or statistical significance. Treat throughput as higher-is-better and latency as lower-is-better.

## Measure and maintain the evidence

1. Identify the affected neoc or NeoCloud story, public operation and workload. Read the [performance guides](../../../_docs/performance/neocloud.md) and the [feature inventory](../../../crates/neocloud/benchmarks/features/README.md). For a binding, inspect its [paired fixture](../../../crates/neoc/benchmarks/openresty/module_cases.json). If a capability is missing, add its workload and correctness check before taking timings.
2. Match useful work across runtimes: input bytes, expected output or side effect, backend, cache warmth, concurrency, isolation and limits. Keep OpenResty’s LuaJIT and optimized libraries enabled. Record material differences such as a helper process, a worker pool, or a mock store. For host-specific features, time their own acceptance scenario and state the missing equivalent. A skipped or expected-failing case supplies no performance reference.
3. For a fast coverage and external release audit, run `gh workflow run performance-matrix.yml --ref main -f suite=inventory` and inspect its CSV. Select the matching measurement job for a timing reference. Library pairs measure warm calls; CLI pairs measure process launch; feature suites time black-box requirements and keep setup, call and teardown separate. Service tests measure valid throughput, p95/p99, failures and dropped arrivals for both runtimes on two vCPUs and 2 GiB. Inspect per-route evidence, especially DynamoDB and upstream JSON. Profiling belongs in a separate diagnostic run.
4. Dispatch from the repository root. Use calibration when introducing a workload or runner profile. Use check to grade a candidate against its accepted reference. Follow the resulting run ID to completion and inspect the **measurement job**, including its artifact. Validation-only success and a skipped measurement are insufficient.

```sh
gh workflow run performance-matrix.yml --ref main -f mode=calibrate -f suite=all
gh workflow run performance.yml --ref main -f mode=hosted-calibrate
gh workflow run performance-neighbors.yml --ref main -f mode=calibrate -f profile=all
gh run watch RUN_ID --exit-status
```

To reproduce a failing feature on the GitHub architecture, use `gh workflow run performance-matrix.yml --ref main -f mode=probe -f suite=neocloud-api -f test_filter=test_name`. Probes record three rounds with a pytest filter. Promotion requires a full calibration.

For repeat checks against committed snapshots, run the matching workflows.

```sh
gh workflow run performance-matrix.yml --ref main -f mode=check -f suite=all
gh workflow run performance.yml --ref main -f mode=hosted-check
gh workflow run performance-neighbors.yml --ref main -f mode=check -f profile=all
```

The four-CPU GitHub-hosted service lane (`-f mode=hosted-calibrate` for a new reference) has its own reference. Its artifact is named `neoc-performance-hosted-ATTEMPT`, where ATTEMPT is the numeric GitHub run attempt. Keep hardware profiles separate. A local replay is useful for diagnosis and must retain its local provenance.

5. Inspect the raw repetitions, input and fixture identities, trial order, hashes, resource configuration and checker output. Compare both absolute cost and relative performance against OpenResty. Keep errors, dropped arrivals and displaced work visible. A changed checksum, incompatible runner, or unstable control requires investigation or a separately identified calibration. Before a notable failed artifact expires, retain the raw trials and gate verdict alongside a source receipt in the benchmark directory. Record the signed change of each runtime and the change in their ratio. A different hosted CPU or moving OpenResty control calls for replaying the accepted revision on the candidate runner. If the control still moves beyond tolerance there, record the result as inconclusive.
6. For an accepted matrix calibration, run `scripts/lute.sh run crates/neocloud/benchmarks/features/accept.luau RUN_ID SUITE` for each successful lane (`cli` is in the modules artifact). For the four-app GitHub-hosted calibration, run `scripts/lute.sh run crates/neocloud/benchmarks/openresty/accept.luau RUN_ID --source REVISION`. For the ten-app GitHub-hosted CPU and I/O calibrations, run `scripts/lute.sh run crates/neocloud/benchmarks/openresty/neighbors/accept.luau RUN_ID --source REVISION` for both profiles in one run or pass `--profile cpu` or `--profile io` to promote a single profile. Both importers validate the measurement job, raw trials and artifact digest and record the run, attempt, measured revision and checksums. Review the resulting references, source receipts and raw evidence before committing. Re-run in check mode to establish repeatability. After promoting the feature references, run `bench.luau validate --out <scratch>` and copy its `coverage.csv` to `crates/neocloud/benchmarks/features/references/coverage.csv`. For a new library reference, regenerate the adjacent `libraries.csv` with `scripts/lute.sh run crates/neoc/benchmarks/openresty/paired.luau table <modules.json> --out <libraries.csv>`. Its per-call medians and paired cost ratios come directly from the accepted samples. The feature CSV counts passing tests that have a GitHub timing for each criterion. Preserve old references in Git history. Add a dated public journal entry when a finding changes user guidance.

For optimizing an individual binding after a measured regression, use the [module tuning skill](../tune-neoc-module/SKILL.md) for the identical-binary control, CPU profile and paired implementation trial.

CLI reference environments: the Luau `cli_cases` writes no `environment.python` (the Python interpreter's version is not part of a Luau run), and `cli_cases.grade` ignores that field when it compares a pre-port reference such as `references/cli.json`, so the committed reference still grades. The next CLI calibration drops the field.

Spec test ids: the feature lanes name tests by the Luau spec runner's id (`neoc/test_001_run_with_only_allowed_modules::a script with no require never stops to ask at a terminal`). References accepted before that name tests by pytest node id; `features/migrate_spec_ids.luau` renames them through `spec/pytest-ids.json` and re-seals each lane's receipt (`id_migration` records the map and the accepted snapshot's digest; `migrate_spec_ids.luau verify` proves it). The raw trials stay as accepted.
