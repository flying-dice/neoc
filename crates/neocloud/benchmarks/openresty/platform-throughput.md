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

## HTTP handler wake regression

The comparison used an Apple M5 and the same two guest vCPUs and 2 GiB for each runtime in turn. OpenResty ran two LuaJIT workers with `multi_accept on`, CJSON and pooled upstream connections. NeoCloud used two Tokio workers, two VMs per app and eight HTTP handlers per VM. The load generator and backing services had separate CPU sets. Request tracing was disabled for all scored trials.

Each 12-second profile ran three times per runtime, alternating order. The separate soak ran three 60-second trials per runtime with 32 concurrent clients. The tables report the median of the three trial measurements. Invalid responses and dropped arrivals are summed across all three trials.

| Session | Load | Runtime | Valid req/s | p50 (ms) | p95 (ms) | p99 (ms) | Invalid | Dropped |
| --- | --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Before | 400 req/s | NeoCloud | 400.1 | 0.39 | 3.59 | 5.74 | 0 | 0 |
| Before | 400 req/s | OpenResty | 400.1 | 0.22 | 4.05 | 4.81 | 0 | 0 |
| Before | 32 clients | NeoCloud | 3,190.3 | 0.67 | 43.56 | 55.45 | 3 | 0 |
| Before | 32 clients | OpenResty | 2,517.5 | 4.18 | 43.75 | 55.20 | 0 | 0 |
| Candidate | 400 req/s | NeoCloud | 400.1 | 0.36 | 2.64 | 6.76 | 0 | 0 |
| Candidate | 400 req/s | OpenResty | 400.1 | 0.22 | 4.00 | 4.86 | 0 | 0 |
| Candidate | 32 clients | NeoCloud | 3,010.8 | 0.72 | 46.40 | 59.71 | 0 | 0 |
| Candidate | 32 clients | OpenResty | 2,473.3 | 9.97 | 36.58 | 55.13 | 0 | 0 |
| Candidate soak | 32 clients | NeoCloud | 2,911.3 | 0.75 | 48.16 | 63.95 | 0 | 0 |
| Candidate soak | 32 clients | OpenResty | 2,380.2 | 5.76 | 44.42 | 61.60 | 0 | 0 |

**Per-route p95 at 400 offered requests/s (ms)**

| Route | NeoCloud before | OpenResty before | NeoCloud candidate | OpenResty candidate |
| --- | ---: | ---: | ---: | ---: |
| HTTP GET | 0.30 | 0.19 | 0.24 | 0.15 |
| 1 KiB JSON POST | 0.38 | 0.20 | 0.35 | 0.18 |
| Large upstream JSON, two fields | 2.81 | 5.15 | 2.52 | 5.01 |
| PostgreSQL | 0.99 | 2.30 | 0.86 | 2.34 |
| Valkey | 0.41 | 0.28 | 0.34 | 0.28 |
| DynamoDB | 5.44 | 2.66 | 3.98 | 2.79 |

**Per-route p95 at 32 clients (ms)**

| Route | NeoCloud before | OpenResty before | NeoCloud candidate | OpenResty candidate |
| --- | ---: | ---: | ---: | ---: |
| HTTP GET | 1.03 | 5.68 | 1.11 | 10.55 |
| 1 KiB JSON POST | 1.06 | 5.71 | 1.11 | 10.96 |
| Large upstream JSON, two fields | 3.01 | 16.40 | 3.64 | 27.76 |
| PostgreSQL | 1.62 | 8.96 | 1.89 | 20.46 |
| Valkey | 0.88 | 8.67 | 0.97 | 15.85 |
| DynamoDB | 53.63 | 53.61 | 57.82 | 53.37 |

The NeoCloud soak recorded 0 invalid responses in 523,481 requests across the three trials.

**Longest response observed during the 32-client soak (ms)**

| Runtime | Large upstream JSON | DynamoDB | PostgreSQL |
| --- | ---: | ---: | ---: |
| NeoCloud | 41.61 | 571.61 | 69.53 |
| OpenResty | 153.59 | 626.22 | 112.57 |

### Why requests stalled

A separate pre-fix replay traced two 15-second trials at 32 clients. The load generator recorded one DynamoDB HTTP 500, three upstream JSON HTTP 500s and four PostgreSQL client timeouts. Three further upstream JSON reads succeeded around the three-second deadline. The affected SQL handlers were cancelled near the four-second client deadline.

For each of the three failed JSON reads, a packet capture in the worker network namespace showed the complete 604,548-byte HTTP response, including headers, arriving in 0.56, 0.86 or 2.53 ms. The three-second waits happened after those bytes reached the worker.

A deterministic Luau binding test reproduced two wakes reaching the executor together when I/O became ready at the end of a VM time slice. The old scheduler could consume the combined wake and park the ready handler. The fix schedules one follow-up poll after a time slice. An idle I/O wait still sleeps, and the existing deadlines still apply.

Run the scored profile with `BENCH_HTTP_CONCURRENCY=8 ./run.sh` and reproduce the soak with `BENCH_HTTP_CONCURRENCY=8 BENCH_MODE=concurrency BENCH_ROUNDS=3 BENCH_DURATION=60 BENCH_VUS=32 ./run.sh` from this directory. Use a fresh result directory for each session.

The source image digests, times, per-route p50/p95/p99 values and individual trial results are recorded with the host compiler observations. An earlier rehearsal coincided with heavy Rust compilation and was excluded. The before and candidate images were built from different working trees, including diagnostics changes. The deterministic test isolates the scheduler change. The performance figures describe each whole image. [Raw measurements](reference-wake-arm64-m5.json)

## Reproduction

The HTTP candidate was built from commit `651069a2`. Commit `59d391ba` adds the SQL transaction change. The per-route PostgreSQL row and the dedicated-runner replay use that second image. The other isolated route and ten-app trials use the HTTP candidate. The serial baseline reused the image identified in the [previous scheduler measurements](neighbors/reference-scheduled-io-arm64-m5.json). Each session alternated runtimes and used the same k6 routes, payloads, backing services, CPU sets and memory budgets. The host was an Apple M5 with a ten-vCPU Docker Desktop VM. The dedicated Linux runner requires its own calibration. [Raw trials, image digests and provenance](reference-platform-arm64-m5.json)

From this benchmark directory, run the following commands, using a fresh results directory for each invocation. Set `BENCH_WORKLOAD` to reproduce an individual route. The neighbor harness defaults to isolated OpenResty.

```sh
BENCH_MODE=concurrency BENCH_VUS=16 BENCH_ROUNDS=3 BENCH_DURATION=6 BENCH_HTTP_CONCURRENCY=8 ./run.sh
BENCH_HTTP_CONCURRENCY=8 ./run.sh
NEIGHBOR_NOISE_OPERATION=io NEIGHBOR_DURATION=6 BENCH_HTTP_CONCURRENCY=8 ./neighbors/run.sh
NEIGHBOR_NOISE_OPERATION=cpu NEIGHBOR_DURATION=6 ./neighbors/run.sh
```
