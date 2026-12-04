# NeoCloud HTTP throughput on two CPUs

The previous NeoCloud reference image completed 1,440 valid mixed requests/s with 16 clients. The HTTP changes reached 1,919 with existing serial app manifests and 2,519 when each VM could admit eight HTTP requests. Across those three sessions the paired OpenResty control ranged from 1,793 to 2,151 requests/s.

| Four-app mix, 16 clients | NeoCloud req/s | OpenResty req/s | NeoCloud p95 | OpenResty p95 |
| --- | ---: | ---: | ---: | ---: |
| Previous scheduler reference image, serial | 1,440 | 2,114 | 61.62 ms | 26.79 ms |
| HTTP changes, serial | 1,919 | 2,151 | 35.13 ms | 29.72 ms |
| HTTP changes, eight HTTP requests per VM | 2,519 | 1,793 | 28.36 ms | 29.95 ms |

All three sessions completed three paired six-second trials with no invalid responses. The fixed client count measures achieved throughput for this workload. OpenResty's movement across sessions gives a sense of host variation.

## Ten isolated apps

Each runtime shared 2 vCPUs and 2 GiB across all ten apps. OpenResty ran an ingress and two worker processes per app with `multi_accept on`. NeoCloud ran two Tokio workers and two Luau VMs per app. The foreground replay offered 1,200 requests/s across ten apps. Eight additional clients continuously hit one app. Values are medians of three six-second trials. Every foreground and noisy request succeeded with zero dropped arrivals.

| Additional workload | NeoCloud jobs/s | OpenResty jobs/s | Other nine apps' p99 on NeoCloud | Other nine apps' p99 on OpenResty |
| --- | ---: | ---: | ---: | ---: |
| Fetch a response delayed by 30 ms, eight HTTP slots per VM | 246.7 | 250.7 | 0.92 ms | 0.88 ms |
| Hash 16 MiB, one HTTP slot per VM | 238.2 | 212.5 | 11.02 ms | 6.62 ms |

The earlier serial reference completed 61.5 delayed fetches/s. Concurrent admission allows another handler to run when one is waiting on a socket. The CPU case kept all foreground requests flowing, with a longer tail on NeoCloud. These measurements cover warm serving. Hot deployment and revision isolation are exercised separately by the serving-node tests.

## Per-route throughput

Sixteen clients repeatedly requested one route at a time. Each row gives the median of three paired six-second trials. DynamoDB used signed GetItem requests against LocalStack with one backing CPU. The projection route read two fields from a 604,292-byte upstream JSON document.

| Operation | NeoCloud req/s | OpenResty req/s | NeoCloud p95 | OpenResty p95 | Invalid responses, NeoCloud / OpenResty |
| --- | ---: | ---: | ---: | ---: | ---: |
| Small HTTP response | 28,594 | 27,616 | 1.43 ms | 1.45 ms | 0 / 0 |
| Parse a 1 KiB JSON request | 27,254 | 29,168 | 1.49 ms | 1.41 ms | 0 / 0 |
| Read two upstream JSON fields | 1,273 | 445 | 18.85 ms | 67.12 ms | 0 / 0 |
| PostgreSQL read | 9,761 | 10,798 | 2.32 ms | 4.29 ms | 0 / 0 |
| Valkey read | 27,242 | 27,696 | 1.43 ms | 1.44 ms | 0 / 0 |
| DynamoDB GetItem | 652 | 623 | 52.01 ms | 42.87 ms | 0 / 0 |

## Dedicated-runner workload on the local machine

The dedicated Actions profile uses 400 offered requests/s and a separate saturation run with 32 clients. This local replay used the same parameters, with three twelve-second trials. Four-app OpenResty used the existing two shared workers with upstream keep-alive and the default multi_accept setting. The ten-app comparison above used separate worker pools for each app.

| Profile | NeoCloud valid req/s | OpenResty valid req/s | NeoCloud p95 | OpenResty p95 | Invalid responses, NeoCloud / OpenResty |
| --- | ---: | ---: | ---: | ---: | ---: |
| 400 offered req/s | 400 | 400 | 2.04 ms | 4.13 ms | 0 / 0 |
| 32 closed clients | 3,393 | 2,611 | 41.64 ms | 50.57 ms | 7 / 0 |

The final image also served 3,020 valid requests/s on the 16-client mix against 2,134 on OpenResty. The p95 values were 21.53 ms and 29.67 ms with 1 and 0 invalid responses respectively.

Before combining transaction setup, PostgreSQL alone served 7,807 reads/s against 12,207 on OpenResty. After the change it served 9,761 against 10,798. NeoCloud retains four connections per app per node, the app login and transaction-local schema and timeout. OpenResty uses pgmoon with a four-connection pool per worker and the benchmark login.

The final 32-client comparison failed the zero-error check. Seven of 121,268 requests failed validation. The upstream JSON route reported its three-second deadline, and the pinned AWS client received no response handle on the DynamoDB route. The fixed-rate comparison passed.

On the HTTP candidate, the 32-client mixed run returned one invalid DynamoDB response in 106,281 requests. A separate three-trial diagnostic replay reproduced one failure and identified the original three-second upstream fetch deadline. The benchmark counts these errors and fails a run if any occur. In a further three-trial replay, supplying the two service addresses through the NeoCloud container’s hosts file still produced two invalid responses. Bypassing Docker DNS did not eliminate the failure. The deadline and success criteria stayed fixed throughout.

## Reproduction

The HTTP candidate was built from commit `651069a2`. Commit `59d391ba` adds the SQL transaction change. The per-route PostgreSQL row and the dedicated-runner replay use that second image. The other isolated route and ten-app trials use the HTTP candidate. The serial baseline reused the image identified in the [previous scheduler measurements](neighbors/reference-scheduled-io-arm64-m5.json). Each session alternated runtimes and used the same k6 routes, payloads, backing services, CPU sets and memory budgets. The host was an Apple M5 with a ten-vCPU Docker Desktop VM. The dedicated Linux runner requires its own calibration. [Raw trials, image digests and provenance](reference-platform-arm64-m5.json)

From this benchmark directory, run the following commands, using a fresh results directory for each invocation. Set `BENCH_WORKLOAD` to reproduce an individual route. The neighbor harness defaults to isolated OpenResty.

```sh
BENCH_MODE=concurrency BENCH_VUS=16 BENCH_ROUNDS=3 BENCH_DURATION=6 BENCH_HTTP_CONCURRENCY=8 ./run.sh
BENCH_HTTP_CONCURRENCY=8 ./run.sh
NEIGHBOR_NOISE_OPERATION=io NEIGHBOR_DURATION=6 BENCH_HTTP_CONCURRENCY=8 ./neighbors/run.sh
NEIGHBOR_NOISE_OPERATION=cpu NEIGHBOR_DURATION=6 ./neighbors/run.sh
```
