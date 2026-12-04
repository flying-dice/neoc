# Four-app NeoCloud and OpenResty benchmark

Run the NeoCloud node and the single OpenResty worker with one CPU and 512 MiB each.
Both use the same VM CPU, at different times. The load generator, PostgreSQL, Valkey
and LocalStack have their own caps and CPU sets. Docker Compose starts a disposable
project with an internal network and no published ports.

| App | Workload | NeoCloud | OpenResty |
| --- | --- | --- | --- |
| HTTP | Small JSON GET and a 1 KiB JSON POST | `neocloud:http` | ngx Lua and cjson |
| PostgreSQL | Indexed read of one text value | `neocloud:sql` | pgmoon |
| Redis | GET of one seeded value on Valkey | `neocloud:cache` | `lua-resty-redis` |
| DynamoDB | Signed GetItem on LocalStack | [neoc-vnd-aws](https://github.com/flying-dice/neoc-vnd-aws) with `lib:http` | Kong `lua-resty-aws` |

NeoCloud uses its default two VMs per app with one Tokio worker thread. OpenResty uses
four locations in a single LuaJIT worker. The stacks share the same backing services
and data, and each runtime uses its own HTTP serving and client libraries. The benchmark
measures the whole path, including driver and emulator behavior. It covers warm
keep-alive HTTP/1.1 over the Docker network. It excludes TLS, proxies and cold starts.

## Run

On a recursive NeoC checkout, use Docker with Compose, six available vCPUs, Python 3,
and `curl` and `shasum` on PATH. Run from the repository root.

```sh
BENCH_RESULTS=/tmp/neoc-reference crates/neocloud/benchmarks/openresty/run.sh
```

The default is three repeats per runtime at 400 offered requests/s and three repeats
at 32 concurrent virtual users. Each trial lasts 12 seconds after preflight. In the
mixed workload each app gets a quarter of the traffic, with GET and POST splitting
the HTTP app's share. The harness alternates the runtime order and checks the expected
response for every request. It saves per-run JSON and image/resource provenance.
Latency measures HTTP send, wait and receive time, excluding connection establishment.

Use `BENCH_RATE`, `BENCH_VUS`, `BENCH_ROUNDS`, and `BENCH_DURATION` to change trial
parameters. Use `BENCH_WORKLOAD=http|json|postgres|redis|dynamo` for an individual
case. Compose exposes `BENCH_RUNTIME_CPU`, `BENCH_LOAD_CPUS`, `BENCH_POSTGRES_CPU`,
`BENCH_REDIS_CPU` and `BENCH_LOCALSTACK_CPU` for equivalent CPU allocation on a
different runner. Build a fresh NeoCloud image by default or explicitly select an
existing image with `BENCH_SKIP_BUILD=1` and `BENCH_NEO_IMAGE`.

## Compare a later run

Use the same Docker runner, CPU budgets and trial parameters. Take a local reference
with no dropped arrivals at the offered rate before using it as a gate.

```sh
BENCH_RESULTS=/tmp/neoc-candidate crates/neocloud/benchmarks/openresty/run.sh \
  --baseline /tmp/neoc-reference --tolerance 0.15
```

The example tolerance allows a 15% increase in each NeoCloud p95 at fixed rate and
a 15% decrease in NeoCloud throughput at fixed concurrency. The report also shows
OpenResty's results as a control for changes in the machine, network or backing
services. Set the tolerance from repeated runs on the intended runner.

## Dedicated GitHub Actions runner

The **NeoCloud performance** workflow validates the harness on GitHub-hosted Linux.
It collects and grades measurements on a dedicated Linux runner with Docker
Compose, six available CPU IDs, `lscpu`, Python 3, `curl`, and `shasum`. Add the
runner with the `neoc-performance` label to the `neoc-performance` organization
runner group. Give NeoC access and restrict the group to
`flying-dice/neoc/.github/workflows/performance.yml@refs/heads/main`. The workflow
runs measurements from `main` only and serializes benchmark jobs.

1. Dispatch **calibrate** from `main`. Repeat calibration on that machine until
   both stacks serve the offered load without drops and percentiles are stable.
2. Commit a calibration artifact's `baseline.json` as `reference-dedicated.json`
   next to this README. This enables grading on relevant pushes to `main`. The
   report checks the runner identity when grading. Use **check** for a manual run.

The initial defaults are 15% for the NeoCloud p95 and fixed-concurrency throughput
checks and 30% for its fixed-rate DynamoDB p99. Calibrate those with
`NEOC_PERF_TOLERANCE` and `NEOC_PERF_DYNAMO_P99_TOLERANCE`. The job summary reports
OpenResty's deltas as the control. Results, provenance and the snapshot are
uploaded even when grading fails.

## Initial reference

On an Apple M5 with an arm64 Docker Linux VM, three 12-second trials per mode
produced the following median results. Both stacks had zero bad responses and
zero dropped fixed-rate arrivals.

| Mixed load | NeoCloud | OpenResty |
| --- | ---: | ---: |
| 400 requests/s p50 | 0.38 ms | 0.22 ms |
| 400 requests/s p95 | 3.17 ms | 2.66 ms |
| 400 requests/s p99 | 9.27 ms | 4.99 ms |
| 32 VUs throughput | 3,304 req/s | 4,036 req/s |
| 32 VUs p95 | 46.16 ms | 35.87 ms |

DynamoDB had the largest tail latency on both stacks. The
[reference samples](reference-arm64-m5.json) include all 12 trials, per-case
latencies and image provenance. Pass this file to `--baseline` to compare on
the same runner. The fixed-concurrency throughput includes LocalStack and the
other backends in the measured path.

## Where NeoCloud loses ground

| Warm case at 400 mixed requests/s | NeoCloud p95 | OpenResty p95 | NeoCloud p99 | OpenResty p99 |
| --- | ---: | ---: | ---: | ---: |
| HTTP GET | 0.37 ms | 0.25 ms | 1.60 ms | 0.65 ms |
| JSON POST | 0.46 ms | 0.29 ms | 1.64 ms | 0.56 ms |
| PostgreSQL | 1.51 ms | 0.58 ms | 6.01 ms | 1.27 ms |
| Redis | 0.64 ms | 0.34 ms | 2.62 ms | 0.65 ms |
| DynamoDB | 5.24 ms | 4.60 ms | 29.12 ms | 6.07 ms |

PostgreSQL has the largest absolute p95 gap at this offered rate. DynamoDB has
the largest p99 gap. At 32 mixed VUs, DynamoDB p95 reached 61.89 ms in NeoCloud
and 45.75 ms in OpenResty. In the same run, HTTP, JSON, PostgreSQL and Redis each
had a lower p95 on NeoCloud.

### DynamoDB-only controls

Each result is the median of three eight-second, 32-VU trials on the same
Docker runner. The runtime budget stayed at one vCPU and 512 MiB. Each stack
had zero bad responses.

| Variant | NeoCloud req/s | NeoCloud p95 | OpenResty req/s | OpenResty p95 |
| --- | ---: | ---: | ---: | ---: |
| Default | 950 | 53.91 ms | 1,103 | 44.76 ms |
| NeoCloud 8 VMs per app. OpenResty upstream keepalive enabled | 1,032 | 58.59 ms | 1,202 | 41.13 ms |
| Default runtimes. LocalStack 2 CPUs | 939 | 62.12 ms | 1,009 | 46.59 ms |

NeoCloud holds the per-VM gate through the handler's upstream I/O. Eight VMs
improved throughput by about 9% in isolation and increased p95. This points to
a concurrency trade-off in the default pool. Giving LocalStack an extra CPU
produced no throughput gain on this runner. [NeoCloud VM gate](../../crates/sandbox/src/vm.rs)

The reference uses a fresh upstream connection per request for both clients.
NeoC closes it after reading the body, and the Kong SDK closes it unless
`keepalive_idle_timeout` is set. Enabling the SDK's keepalive improved OpenResty's
throughput by about 9% in the isolated run. Connection reuse is worth testing
on NeoC, especially with TLS. The original gap already exists with both clients
closing their sockets. [NeoC transport](../../../neoc-net/src/exchange.rs) · [Kong request executor](https://github.com/Kong/lua-resty-aws/blob/1.7.3/src/resty/aws/request/execute.lua)

At 100 DynamoDB-only requests/s, the default p95 was 6.61 ms on NeoCloud and
5.84 ms on OpenResty. OpenResty's individual p99s varied from 7.9 to 55.5 ms,
which reverses the mixed test's median p99 ordering. Calibrate tails on the
dedicated runner. Measuring VM wait, connect time and request service time
separately would show how much of the remaining p95 gap belongs to each stage.

Repeat the first two rows with `BENCH_WORKLOAD=dynamo BENCH_RATE=100 BENCH_DURATION=8`
and, for the second row, `BENCH_VM_POOL_SIZE=8 BENCH_OPENRESTY_DYNAMO_KEEPALIVE_MS=60000`.
Use `BENCH_MODE=concurrency BENCH_LOCALSTACK_CPU=5-6 BENCH_LOCALSTACK_CPUS=2` for
the third row on a Docker host with at least seven available CPU IDs.
