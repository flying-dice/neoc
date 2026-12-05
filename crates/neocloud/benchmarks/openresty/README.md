# Four-app NeoCloud and OpenResty benchmark

The [ten-app noisy-neighbour test](neighbors/README.md) measures how heavy CPU
traffic to one app affects its peers. Use the [operator diagnostics](../diagnostics/README.md) to replay either workload with request traces, native profiling tools and cgroup measurements.

Run NeoCloud and OpenResty with two vCPUs and 2 GiB each. Both use the same CPU
pair, at different times. The load generator, PostgreSQL, Valkey, LocalStack and
JSON upstream have separate caps. The default layout gives each service its own
CPU set. Docker Compose starts a disposable project with no published ports.

| App | Workload | NeoCloud | OpenResty |
| --- | --- | --- | --- |
| HTTP | Small JSON GET, 1 KiB JSON POST, and two fields from a 604,292-byte upstream response | `neocloud:http`, `lib:http` | [ngx_lua](https://github.com/openresty/lua-nginx-module), [lua-resty-http](https://github.com/ledgetech/lua-resty-http), [CJSON](https://github.com/openresty/lua-cjson) and [lua-rapidjson](https://github.com/xpol/lua-rapidjson/tree/v0.7.2) |
| PostgreSQL | Indexed read of one text value | `neocloud:sql` | [pgmoon](https://github.com/leafo/pgmoon) |
| Redis | GET of one seeded value on Valkey | `neocloud:cache` | [lua-resty-redis](https://github.com/openresty/lua-resty-redis) |
| DynamoDB | Signed GetItem on LocalStack | [neoc-vnd-aws](https://github.com/flying-dice/neoc-vnd-aws) with `lib:http` | [Kong lua-resty-aws 1.7.3](https://github.com/Kong/lua-resty-aws/tree/1.7.3) |

NeoCloud uses its default two VMs per app and two Tokio worker threads. OpenResty
uses two workers with `multi_accept on`, LuaJIT, its bundled CJSON parser and upstream HTTP keepalive. Each run checks the effective listener setting and saves it in `provenance.txt`.
The stacks share the same backing services
and data, and each runtime uses its own HTTP serving and client libraries. The benchmark
measures the whole path, including driver and emulator behavior. It covers warm
keep-alive HTTP/1.1 over the Docker network. It excludes TLS, proxies and cold starts. The DynamoDB control calls `DynamoDB:getItem` through Kong’s generated client, including its SigV4 signer. The hosted receipt records the SDK and transport versions. [SDK API](https://kong.github.io/lua-resty-aws/classes/AWS.html) · [Four-app results by route](../../../../_docs/performance/neocloud.md#four-app-http-service)

## Run

On a recursive NeoC checkout, use Docker with Compose, eight available vCPUs, Python 3,
and `curl` and `shasum` on PATH. Run from the repository root.

```sh
BENCH_RESULTS=/tmp/neoc-reference crates/neocloud/benchmarks/openresty/run.sh
```

The default is three repeats per runtime at 400 offered requests/s with 64
preallocated load-generator VUs, and three at 32 concurrent virtual users.
Each trial lasts 12 seconds after preflight. In the
mixed workload each app gets a quarter of the traffic, with the three HTTP cases
splitting the HTTP app's share. The harness alternates the runtime order and checks the expected
response for every request. It saves per-run JSON and image/resource provenance.
Latency measures HTTP send, wait and receive time, excluding connection establishment.

Use `BENCH_RATE`, `BENCH_RATE_VUS`, `BENCH_VUS`, `BENCH_ROUNDS`, and `BENCH_DURATION` to change trial
parameters. Use `BENCH_WORKLOAD=http|json|projection|postgres|redis|dynamo` for an individual
case. In the default `select` mode NeoCloud and OpenResty fetch the same JSON object,
validate the whole input and retain the two requested fields in the script.
Set `BENCH_NEO_JSON_MODE=full BENCH_OPENRESTY_JSON_MODE=full` to compare full decoding
against bundled CJSON. The modes can also be changed independently for diagnosis.
The harness requires matching modes for mixed and projection baselines. The earlier
mixed and projection timings used full CJSON on OpenResty. Compose exposes `BENCH_RUNTIME_CPUS`, `BENCH_LOAD_CPUS`,
`BENCH_POSTGRES_CPU`, `BENCH_REDIS_CPU`, `BENCH_LOCALSTACK_CPU` and `BENCH_UPSTREAM_CPU` for equivalent CPU allocation on a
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
a 15% decrease in NeoCloud throughput at fixed concurrency. Each latency check
allows the larger of the percentage tolerance or 0.1 ms. The report requires
matching workload groups, repetitions and routes. It flags OpenResty drift and
checks changes in NeoCloud's throughput and scored tail-latency ratios to the
paired OpenResty control. Set tolerances from repeated runs on the intended runner.

## Standard GitHub-hosted comparison

Dispatch **hosted-calibrate** from `main` in the **NeoCloud performance** workflow.
It builds NeoCloud from the workflow revision and compares it with tuned OpenResty
on a four-vCPU Ubuntu 24.04 x64 runner. Each runtime runs in turn on CPUs 0 and 1
with a 2 GiB limit. k6 uses CPU 2. The separately capped PostgreSQL, Valkey,
LocalStack and JSON upstream containers share CPU 3. Backing-service contention
can affect throughput and tail latency in this profile. The artifact records the
runner image and CPU model, runtime images, limits and individual trials.

Use a calibration with zero invalid responses and dropped arrivals. Commit its
`baseline.json` as `reference-github-hosted.json` next to this README to grade
subsequent relevant pushes to `main`. Dispatch **hosted-check** to grade a manual
run. The default tolerances are 15% for the hosted NeoCloud fixed-rate p95 and
fixed-concurrency throughput checks and 30% for DynamoDB fixed-rate p99. They can
be set with `NEOC_PERF_HOSTED_TOLERANCE` and `NEOC_PERF_HOSTED_DYNAMO_P99_TOLERANCE`.
Use the hosted reference with this four-vCPU profile. GitHub can assign a
different CPU model between runs.

If the CPU model changes or the OpenResty control drifts beyond tolerance, the
hosted workflow measures the accepted NeoCloud revision on the candidate's
runner. Both measurements use the same OpenResty image, backing-service images,
and workload settings. The workflow retains the historical verdict, raw trials,
and same-runner verdict. Persistent control drift fails the check as unresolved.
A replay with a stable control grades the candidate against the measured accepted
revision. Once a dedicated reference is committed, relevant pushes use the
dedicated job and the hosted job can still be dispatched manually.

The first hosted calibration used an Intel Xeon 6975P-C and recorded all twelve
trials with valid responses and zero dropped arrivals. Its results include both
400 offered requests/s and 32 concurrent clients. [Results and source receipt](../../../../_docs/performance/log/2026-12-04-calibrate-the-two-cpu-service-benchmark.md) · [Raw calibration](https://github.com/flying-dice/neoc/blob/c24bd7504bf655a9b6cc06b10da642cb4447a0bd/crates/neocloud/benchmarks/openresty/reference-github-hosted.json)

## Dedicated GitHub Actions runner

The workflow also collects and grades measurements on a dedicated Linux runner with Docker
Compose, eight available CPU IDs, `lscpu`, Python 3, `curl`, and `shasum`. Add the
runner with the `neoc-performance` label to the `neoc-performance` organization
runner group. Give NeoC access and restrict the group to
`flying-dice/neoc/.github/workflows/performance.yml@refs/heads/main`. The workflow
runs measurements from `main` only and serializes benchmark jobs.

1. Dispatch **calibrate** from `main`. Repeat calibration on that machine until
   both stacks serve the offered load without drops and percentiles are stable.
2. Commit a calibration artifact's `baseline.json` as `reference-dedicated.json`
   next to this README. This enables grading on relevant pushes to `main`. The
   report checks the runner identity when grading. Use **check** for a manual run.

The dedicated job uses two VMs per app and `BENCH_HTTP_CONCURRENCY=8`. For a local run set this from 1 to 32. The local default of one reproduces serial HTTP handlers. Calibration records this setting and the regression check requires it to match.

The initial defaults are 15% for the NeoCloud p95 and fixed-concurrency throughput
checks and 30% for its fixed-rate DynamoDB p99. Calibrate those with
`NEOC_PERF_TOLERANCE` and `NEOC_PERF_DYNAMO_P99_TOLERANCE`. The job summary reports
OpenResty's deltas as the control. Results, provenance and the snapshot are
uploaded even when grading fails.

## Bridge and host behavior

For a handler that needs a few fields, keep the large payload out of the
application's working set by selecting them through `lib:http`.

```luau
local http = require("lib:http")
local reply = assert(http.fetch(upstream_url))
assert(reply.ok)
local fields = assert(reply:json_fields({ "id", "state" }))
return { value = fields:get("id") .. ":" .. fields:get("state") }
```

The runtime reads and validates the whole response and retains only the
requested top-level values. Existing body size and cancellation rules apply. The
OpenResty control uses `rapidjson.Document():parse` followed by two JSON Pointer lookups. The
OpenResty parser builds a native DOM while NeoCloud skips unused values during
selective deserialization. Both keep the unused fields out of Lua tables.
OpenResty startup verifies rejection of a malformed unused field, invalid UTF-8,
a raw NUL byte and a missing requested field. k6 checks the exact projection of the shared upstream body.
[Published Lua binding](https://github.com/xpol/lua-rapidjson/tree/v0.7.2)
NeoCloud also encodes JSON handles directly from their Rust document when sending
a reply. Accepted HTTP sockets use TCP_NODELAY, matching Nginx's default for
keep-alive. [Serde selective decoding](https://serde.rs/ignored-any.html) ·
[OpenResty CJSON](https://github.com/openresty/lua-cjson) ·
[OpenResty upstream HTTP client](https://github.com/ledgetech/lua-resty-http) ·
[Nginx TCP_NODELAY](https://nginx.org/en/docs/http/ngx_http_core_module.html#tcp_nodelay)

The node still has two VMs per app by default and a 64 MiB heap limit per VM.
Operators can set `NEOCLOUD_POOL_SIZE` from 1 to 32. One handler holds its VM
through I/O, and the call budget begins after the VM lock is acquired. At
saturation, a request can be queued against a busy VM while a different VM
finishes first. Measure queue time separately before choosing a default pool
change. An app-wide idle VM queue would address that scheduling behavior.

The default SQL pool allows four connections per NeoCloud app on the node.
The OpenResty sample permits four per worker, or eight across the two workers.
Both current controls can reuse upstream HTTP/1.1 connections after reading a
response to completion. NeoCloud pools connections per VM and OpenResty uses
worker-local cosocket pools. The early DynamoDB diagnostic below used a NeoCloud
client that opened a fresh connection for each request.

## HTTP concurrency and SQL transaction setup

The [two-CPU platform comparison](platform-throughput.md) records default and concurrent manifests, route-level throughput, DynamoDB timeouts under saturation and the tail latency of nine apps sharing a node with a busy tenth.

## Two-CPU measurements

These are medians of three eight-second trials on the Apple M5 ARM64 Docker
runner. Both worker containers had a two-vCPU quota, the same two CPU IDs, and
2 GiB of memory. All trials in this table served valid responses, with zero
dropped arrivals at the fixed rate.

| Upstream projection | NeoCloud full decode | NeoCloud selective | OpenResty |
| --- | ---: | ---: | ---: |
| 32 VUs, successful requests/s | 246 | 1,071 | 547–601 |
| 32 VUs, p95 | 246.37 ms | 66.17 ms | 85.12–90.18 ms |
| 100 requests/s, p95 | 15.83 ms | 3.66 ms | 5.20 ms |

The concurrency comparison ran full and selective decoding on the same
NeoCloud executable. The OpenResty column shows the control in both runs.
The fixed-rate full-decode result used the earlier executable. The fixed-rate
OpenResty control in that run was 4.45 ms.

| Mixed workload, 32 VUs | NeoCloud req/s | OpenResty req/s | NeoCloud p95 | OpenResty p95 | NeoCloud DynamoDB p95 | OpenResty DynamoDB p95 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Earlier executable, two VMs per app | 2,010 | 3,469 | 71.55 ms | 36.67 ms | 87.95 ms | 46.83 ms |
| Updated executable, two VMs per app | 2,953 | 2,772 | 55.19 ms | 44.21 ms | 63.98 ms | 58.30 ms |
| Updated executable, four VMs per app | 2,970 | 3,280 | 56.01 ms | 39.62 ms | 71.02 ms | 51.15 ms |

The updated runtime improved the local mixed result. OpenResty's control
varied across runs, and it had lower mixed p95 in each pairing. Four VMs
made little throughput difference and increased NeoCloud's DynamoDB p95.
The default remains two VMs per app.

In the 400 requests/s mixed repeat with 64 load-generator VUs, overall p95
was 2.69 ms on NeoCloud and 4.24 ms on OpenResty. Both served the full offered
load with zero invalid responses or dropped arrivals. The
[two-CPU local sample set](reference-arm64-m5-2cpu.json) pairs this repeat
with the updated two-VM fixed-concurrency trials. Use `BENCH_DURATION=8` to
repeat it on the same runner. The dedicated runner still needs its own calibration.

## Historical one-CPU reference

These results used one vCPU, 512 MiB and the earlier mixed workload without
upstream projection. On an Apple M5 with an arm64 Docker Linux VM, three
12-second trials per mode produced the following median results.

| Mixed load | NeoCloud | OpenResty |
| --- | ---: | ---: |
| 400 requests/s p50 | 0.38 ms | 0.22 ms |
| 400 requests/s p95 | 3.17 ms | 2.66 ms |
| 400 requests/s p99 | 9.27 ms | 4.99 ms |
| 32 VUs throughput | 3,304 req/s | 4,036 req/s |
| 32 VUs p95 | 46.16 ms | 35.87 ms |

DynamoDB had the largest tail latency on both stacks. The
[historical samples](reference-arm64-m5.json) include all 12 trials, per-case
latencies and image provenance. Calibrate the two-CPU workflow with the new workload.

## Historical per-app results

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
