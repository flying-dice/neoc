# 2026-12-04 · OpenResty control drift in the first hosted repeat

The first automatic check repeated the four-app workload on Ubuntu 24.04 image `20261129.29.1`, on an Intel Xeon 6975P-C. Both service containers had two vCPUs and 2 GiB, and the separately capped backing containers shared CPU 3. The check compared source `c24bd7504bf655a9b6cc06b10da642cb4447a0bd` against the `e20cd7127b84d6709fedb5c5aca5463dc2be8023` calibration. The checked-out runtime implementation files were unchanged between those revisions. All twelve trials served valid responses with zero dropped arrivals. [GitHub Actions job, attempt 1](https://github.com/flying-dice/neoc/actions/runs/47447893514/job/145442030169)

| Metric | NeoCloud | Tuned OpenResty | NeoCloud/OpenResty ratio |
| --- | ---: | ---: | ---: |
| 400 requests/s, overall p95 | +2.7% | −1.0% | +3.8% |
| 400 requests/s, DynamoDB p95 | +1.0% | −32.7% | +50.2% |
| 400 requests/s, DynamoDB p99 | −1.4% | −2.4% | +1.0% |
| 32 clients, successful requests/s | +1.4% | +5.7% | −4.1% |

OpenResty's DynamoDB p95 fell from 8.144 ms to 5.480 ms while NeoCloud's rose from 3.127 ms to 3.159 ms. The +50.2% relative change breached the 15% tolerance and failed the check. NeoCloud's absolute result remained within tolerance. This repeat leaves control drift unresolved. A matched replay of the historical and candidate binaries on one runner can test the size and direction of any candidate slowdown. [First calibration](2026-12-04-calibrate-the-two-cpu-service-benchmark.md) · [All twelve trials from the repeat](../../../crates/neocloud/benchmarks/openresty/hosted-repeat-20261204.json)

## Source receipt

- The source and NeoCloud binary image revision were `c24bd7504bf655a9b6cc06b10da642cb4447a0bd`. [Source](https://github.com/flying-dice/neoc/commit/c24bd7504bf655a9b6cc06b10da642cb4447a0bd)
- Artifact `15900828280` from run `47447893514`, attempt `1`, has SHA-256 `5ab993a929c9735e3644221f4e70d4c201fddce6135c807529f7e271eb879036`. The downloaded ZIP matched that digest. [Original artifact](https://github.com/flying-dice/neoc/actions/runs/47447893514/artifacts/15900828280)
- The archived snapshot is the failed check artifact's `baseline.json` with SHA-256 `484e5b7f8ed2fbac885301025eb7edc3dfc688ec028dc94066b326010cee09ef`. Its samples exactly match the twelve k6 JSON files. [Adverse repeat snapshot](../../../crates/neocloud/benchmarks/openresty/hosted-repeat-20261204.json)

## December 5 repeat on a different CPU model

The next completed check used an AMD EPYC 7763 and kernel `7.0.0-1020-azure`. The Intel calibration used kernel `7.0.0-1018-aws`. The Ubuntu runner image and container CPU and memory allocations matched. All twelve trials completed with zero invalid responses and zero dropped arrivals. [GitHub Actions job, attempt 1](https://github.com/flying-dice/neoc/actions/runs/47449524560/job/145447598703)

| Metric | NeoCloud | Tuned OpenResty | NeoCloud/OpenResty ratio |
| --- | ---: | ---: | ---: |
| 400 requests/s, overall p95 | +74.2% | +48.7% | +17.2% |
| 400 requests/s, DynamoDB p95 | +71.9% | +30.9% | +31.3% |
| 400 requests/s, DynamoDB p99 | +58.8% | +24.1% | +28.0% |
| 32 clients, successful requests/s | −33.6% | −33.2% | −0.6% |

Both runtimes lost about a third of their throughput while the throughput ratio changed 0.6%. Several rate tails exceeded tolerance in both absolute and control-relative comparisons. This run leaves the effect of the candidate unresolved because OpenResty's throughput and rate tails also moved beyond tolerance on the alternate host. [Raw AMD-run trials](../../../crates/neocloud/benchmarks/openresty/hosted-repeat-20261205.json)

- The source and NeoCloud binary image revision were `c46f08116d25c6844fbd5c7372fc4dd3c5f28dba`. [Source](https://github.com/flying-dice/neoc/commit/c46f08116d25c6844fbd5c7372fc4dd3c5f28dba)
- Artifact `15902133617` from run `47449524560`, attempt `1`, has SHA-256 `68a1cf93a5cc5cb41887230da5cd26781816108a30c1160420a35c62ca0ac6fb`. The downloaded ZIP matched that digest. [Original artifact](https://github.com/flying-dice/neoc/actions/runs/47449524560/artifacts/15902133617)
- The archived snapshot has SHA-256 `ff0f6e0ad532988eeb8719efb66df673227f3924a8318608f60bf792724fc427`. It exactly matches the artifact snapshot and its twelve k6 JSON files. [Adverse repeat snapshot](../../../crates/neocloud/benchmarks/openresty/hosted-repeat-20261205.json)

## December 5 same-runner replay

The next check detected OpenResty's Redis p95 rising 17.5% against the stored baseline. It built the accepted `e20cd712` NeoCloud revision and measured it on the same Intel Xeon 6975P-C VM as the `e13c10c9` candidate, using the same OpenResty image ID, pinned backing-service images and CPU layout. All 24 trials completed with zero invalid responses and dropped arrivals. [GitHub Actions job, attempt 1](https://github.com/flying-dice/neoc/actions/runs/47450837476/job/145452018572)

Against the same-runner accepted revision, candidate NeoCloud throughput at 32 clients was up 2.5% and overall p95 at 400 requests/s was down 2.8%. OpenResty's overall, PostgreSQL and Redis p95s were down 16.2%, 17.2% and 28.0%, respectively. The grader classified the candidate result as unresolved control drift. The first workflow badge showed success because `tee` masked the grader's exit code. The workflow now propagates that code, and the corrected shell pipeline returned 1 against the archived inputs. [Raw trials and both verdicts](../../../crates/neocloud/benchmarks/openresty/hosted-replay-20261205.json)

- The candidate image source was `e13c10c95daeb8a48b7867c4697827a22d16d0dc`. The accepted image source was `e20cd7127b84d6709fedb5c5aca5463dc2be8023`. The shared OpenResty image ID was `sha256:bc2593a7c21167c288e8391a68f24ef4b3421209ee6b2c75c882edf1e37525eb`. [Candidate source](https://github.com/flying-dice/neoc/commit/e13c10c95daeb8a48b7867c4697827a22d16d0dc) · [Accepted source](https://github.com/flying-dice/neoc/commit/e20cd7127b84d6709fedb5c5aca5463dc2be8023)
- Artifact `15903452592` from run `47450837476`, attempt `1`, has SHA-256 `559bfc6bd6a29efc22ccf6db02a1d06db0dcdca211dcdd8fd9efb1a9f170ab22`. The downloaded ZIP matched that digest, and both snapshots matched all 24 k6 JSON trials. [Original artifact](https://github.com/flying-dice/neoc/actions/runs/47450837476/artifacts/15903452592)

The corrected workflow replayed the accepted revision on the candidate's AMD EPYC 9V74 runner. The evidence checks passed and all scored NeoCloud absolute and relative metrics stayed within tolerance. OpenResty's Redis p95 fell 16.1% against the same-runner reference, so the result remained `unresolved-control-drift`. GitHub recorded exit code `1` for the grading step and marked the job failed. [Corrected GitHub Actions job, attempt 1](https://github.com/flying-dice/neoc/actions/runs/47454911744/job/145465913153)

Artifact `15905174525` from run `47454911744` has SHA-256 `65cf2ee9997399e7db4b1588763034211234a699b85408e9fe443f15f3b67a79`. The downloaded ZIP matched that digest. [Corrected run's raw trials and verdicts](https://github.com/flying-dice/neoc/actions/runs/47454911744/artifacts/15905174525)
