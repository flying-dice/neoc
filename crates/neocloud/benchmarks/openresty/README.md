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
2. Save a calibration artifact's `baseline.json` as `reference-dedicated.json`
   next to this README. The report checks the runner identity when grading.
3. Dispatch **check** from `main` and verify the result, then set the repository
   Actions variable `NEOC_PERF_ENABLED` to `true` to grade relevant pushes to `main`.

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
