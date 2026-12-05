# A selective read changed which runtime finished first

The first GitHub-hosted library calibration ran neoc and OpenResty with LuaJIT on the same two pinned AMD EPYC 7763 vCPUs, with 2 GiB available to each runtime. Ninety operations completed seven alternating pairs each. The table gives median elapsed time per call for a few operations that illustrate where the work happens. [GitHub measurement job](https://github.com/flying-dice/neoc/actions/runs/47445453896/job/145433891645)

| Operation | neoc | OpenResty |
| --- | ---: | ---: |
| Fetch 512 rows of JSON and select two existing fields | 0.580 ms | 0.699 ms |
| Fetch the same JSON, fully decode it and select the fields | 0.960 ms | 0.695 ms |
| Fetch 128 rows from PostgreSQL | 0.615 ms | 0.383 ms |
| Sign a message with Ed25519 | 20.7 µs | 45.0 µs |
| Launch the CLI, evaluate an expression and exit | 4.97 ms | 19.66 ms |

Both HTTP sides checked the status, the two field values and a missing field. The neoc selective API could leave the records array unmaterialized. The OpenResty implementation used the same full CJSON decode in both rows. That difference in how the public API accesses data was enough to change the ordering. The PostgreSQL result includes transfer and row conversion. Each CLI sample launches a fresh process, and its medians come from ten pairs. [Fixture definitions](https://github.com/flying-dice/neoc/blob/5bb5943503911486acea76a157ed082ab25d75c7/crates/neoc/benchmarks/openresty/module_cases.json) · [Library repetitions](https://github.com/flying-dice/neoc/blob/5bb5943503911486acea76a157ed082ab25d75c7/crates/neocloud/benchmarks/features/references/modules.json) · [CLI repetitions](https://github.com/flying-dice/neoc/blob/5bb5943503911486acea76a157ed082ab25d75c7/crates/neocloud/benchmarks/features/references/cli.json)

Small binding timings need their fixture alongside them. For example, the keyring pair reads from two in-memory test backends. Its result describes those calls and cannot establish the cost of an OS keychain. The runner profile, source commit and artifact digest accompany the measurements. [GitHub evidence receipt](https://github.com/flying-dice/neoc/blob/5bb5943503911486acea76a157ed082ab25d75c7/crates/neocloud/benchmarks/features/references/modules.source.json)

The later [native API and module audit](2026-12-04-openresty-feature-and-cost-parity.md) retired the original keyring control and replaced full CJSON decoding in the selective-read pair.
