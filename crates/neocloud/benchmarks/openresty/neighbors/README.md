# Ten apps and one noisy neighbour

This is a single-node interference test. It uses the same 2-vCPU, 2-GiB
worker allocation as the [four-app benchmark](../README.md). NeoCloud uses
two worker threads and its default two Luau VMs per app. The default
OpenResty service has one ingress and two dedicated LuaJIT workers per app.
The ingress and all app workers share one 2-vCPU, 2-GiB container. App
workers keep coroutine I/O, pooled Redis connections and `multi_accept on`.
Valkey runs on a different CPU from the runtimes and the load generator.
[Nginx listener configuration](https://nginx.org/en/docs/ngx_core_module.html#multi_accept)

Ten separately loaded apps in each runtime serve the same operations.
For OpenResty, each app instance uses a loopback listener that accepts
only its own routes. k6 checks the returned app pool identity at startup.
The seeded trace chooses each app with
weights `4, 4, 3, 3, 3, 2, 2, 2, 2, 2`, then picks a small status GET (45%),
a 1 KiB JSON POST (35%), or a Valkey GET (20%). Defaults give each app an
expected 89–178 foreground requests per second. Each pair uses the same
seed and 1,200 offered foreground requests per second.

The noisy phase adds eight continuously active clients requesting SHA-256
of 16 MiB of data from tenant10. The foreground trace stays in place, including
ordinary traffic to tenant10. NeoCloud uses `@neoc/hash` and OpenResty uses the
bundled `resty.sha256` incremental API. Both return the same checked digest. The extra traffic is
closed loop, so its actual throughput is an outcome. Foreground request
arrivals are open loop. [OpenResty SHA-256 API](https://github.com/openresty/lua-resty-string/blob/master/lib/resty/sha256.lua) · [k6 constant-arrival-rate](https://grafana.com/docs/k6/latest/using-k6/scenarios/executors/constant-arrival-rate/)

The aggregate p95 and p99 exclude tenant10 and cover the nine other apps.
The report also gives p95 for each app and separates foreground errors,
dropped arrivals, and noisy requests. HTTP latency measures send, wait and
receive time. This fixture exercises CPU contention between apps on one node.

## Run

Use Docker Compose with at least seven available CPU IDs and Python 3. From the repo root:

```sh
BENCH_RESULTS=/tmp/neoc-ten-apps crates/neocloud/benchmarks/openresty/neighbors/run.sh
```

The wrapper creates and tears down its own Docker project. It builds NeoCloud
by default. To reuse an optimized image, set `BENCH_SKIP_BUILD=1` and set
`BENCH_NEO_IMAGE` to its tag. Tune `NEIGHBOR_RATE`, `NEIGHBOR_DURATION`,
`NEIGHBOR_ROUNDS`, `NEIGHBOR_NOISE_VUS` and `NEIGHBOR_FOREGROUND_VUS`.
By default it runs three 12-second trials per runtime and profile and alternates
the order across repeats. Raw metrics, the image and resource provenance, and a
Markdown report go into `BENCH_RESULTS`.

Use `NEIGHBOR_OPENRESTY_TOPOLOGY=shared` to reproduce the throughput
reference with ten app routes sharing two LuaJIT workers. For the default
isolated run, the provenance includes the ingress and app worker process
tree. The two topologies use identical app handlers.

Use `BENCH_VM_POOL_SIZE=1` to test one NeoCloud VM per app. This uses the
same node-wide setting as `NEOCLOUD_POOL_SIZE=1` in a deployment, so it also
limits the number of concurrent handlers for apps that spend time on I/O.

Set `NEIGHBOR_NOISE_OPERATION=io` to have the eight extra clients call an
HTTP endpoint that waits 30 ms before returning a small JSON response. The
upstream runs on its own CPU. Compare one, two and four VMs with the same
resources and arrival trace. Use a host with at least eight CPU IDs.

```sh
for pool in 1 2 4; do
    BENCH_VM_POOL_SIZE="$pool" BENCH_RESULTS="/tmp/neoc-io-pool-$pool" \
        NEIGHBOR_OPENRESTY_TOPOLOGY=shared \
        NEIGHBOR_NOISE_OPERATION=io NEIGHBOR_DURATION=8 \
        crates/neocloud/benchmarks/openresty/neighbors/run.sh
done
```

The [concurrent HTTP results](../platform-throughput.md) repeat the isolated comparison with two NeoCloud VMs per app and a manifest-controlled HTTP limit.

## Hosted regression check

The former CPU snapshots used `lua-resty-openssl`. Their CPU measurements describe that control only. Both hosted profiles were recalibrated together after adopting `resty.sha256` because the digest fixture contributes to both fingerprints. The earlier I/O samples exercised the same HTTP client and upstream delay. [Current CPU receipt](reference-github-hosted-cpu.source.json) · [Current I/O receipt](reference-github-hosted-io.source.json)

The [ten-app workflow](../../../../../.github/workflows/performance-neighbors.yml) runs the isolated CPU and delayed HTTP profiles on separate Ubuntu 24.04 x86-64 runners. The active runtime uses CPUs 0 and 1 with 2 GiB of memory. k6 uses CPU 2, and PostgreSQL, Valkey and the delayed upstream share CPU 3. The hosted profile offers 600 foreground requests/s for three matched eight-second trials with eight extra clients. NeoCloud uses two VMs per app and allows eight concurrent HTTP handlers per VM.

```sh
gh workflow run performance-neighbors.yml --ref main -f mode=calibrate -f profile=all
gh run watch RUN_ID --exit-status
```

Inspect each successful measurement job and download its `neocloud-neighbors-cpu-ATTEMPT` or `neocloud-neighbors-io-ATTEMPT` artifact. Verify `baseline.sha256`, confirm the calibration's main revision and runner, and review `trials/report.md`. Commit the two accepted snapshots as `reference-github-hosted-cpu.json` and `reference-github-hosted-io.json` in this directory. The workflow uses each accepted snapshot on relevant pushes to main. Run a manual replay with `mode=check` and either individual profile or `profile=all`.

The gate rejects incomplete trials, invalid responses and dropped arrivals. It checks each app's foreground p95, p99 and completed work, plus completed noisy work. It allows up to 15% deterioration in NeoCloud results and up to 15% OpenResty movement in either direction. The latency allowance adds a 0.25 ms noise floor.

When the host CPU model or historical OpenResty control changes, the check rebuilds the accepted NeoCloud revision and replays it on the same runner. The fixtures, traffic settings, allocation and control images must match the candidate. Read `grade.json` for the historical comparison, the same-runner comparison and the outcome. The artifact retains the accepted snapshot and both sets of raw measurements. If OpenResty drifts in the same-runner comparison, the check is inconclusive. Changes to fixtures or traffic settings require a new calibration.

## Comparison with dedicated OpenResty app pools

OpenResty starts two worker processes per app. Each worker loads that app
into its own LuaJIT VM. A two-worker ingress proxies to the app workers over
loopback with upstream keepalive. All these processes share one container
quota. NeoCloud uses two VMs per app inside one host process and dispatches
directly. The comparison matches app ownership of the VMs and total node
resources. The OpenResty setup has process boundaries and a proxy hop, while
NeoCloud enforces a Lua heap cap and a request gate per VM. OpenResty app
workers keep normal coroutine scheduling.

The fixture starts all ten OpenResty pools before measurement and warms both
runtimes in each trial. These timings cover warm requests. App deployment,
revision swaps and cold starts require a separate test.

For each workload, three matched eight-second baseline trials offered 1,200 foreground
requests/s and added eight continuous clients to tenant10. Both runtimes
served the foreground traffic with zero response errors or dropped arrivals.

| Tenant10 workload | Result | NeoCloud | OpenResty with app pools |
| --- | --- | ---: | ---: |
| CPU | Successful hash jobs/s | 336.2 | 367.9 |
| CPU | Other nine apps' p99 | 76.54 ms | 6.89 ms |
| HTTP I/O | Successful upstream requests/s | 63.5 | 254.0 |
| HTTP I/O | Upstream route p95 | 195.47 ms | 34.01 ms |
| HTTP I/O | Other nine apps' p99 | 1.10 ms | 1.28 ms |

In this setup the OpenResty CPU jobs ran on tenant10's own worker processes,
so the OS could schedule other apps' workers while tenant10 was busy.
In the I/O profile, OpenResty continued to overlap socket waits inside each
app pool. Its throughput was in the same range as the shared-worker trials
below. See the [CPU](reference-isolated-cpu-arm64-m5.json) and
[I/O](reference-isolated-io-arm64-m5.json) archives for per-trial and
per-app results.

### Cooperative HTTP scheduling

Busy NeoCloud HTTP handlers yield at Luau interrupt points when their
roughly 2 ms scheduling slice runs out. Each request keeps its VM turn and
wall-clock deadline. The node checks Tokio socket and timer events every
four scheduler ticks. Long synchronous native calls can run through the
slice until control returns to Luau.

| CPU-load result | NeoCloud baseline | NeoCloud with yielding | NeoCloud with yielding and shorter I/O polling | OpenResty control for the final run |
| --- | ---: | ---: | ---: | ---: |
| Other nine apps' p99 | 76.54 ms | 40.49 ms | 11.70 ms | 3.59 ms |
| Completed hash jobs/s | 336.2 | 325.0 | 279.0 | 285.0 |

All runs used two NeoCloud VMs per app, two Tokio threads, and 2 vCPUs
and 2 GiB per runtime. Every configuration served 1,200 foreground
requests/s with zero errors and dropped arrivals. With the same eight
hash clients, the OpenResty control's median throughput was 367.9 jobs/s
in the baseline run, 354.5 jobs/s in the yielding run, and 285.0 jobs/s in
the final run. The separate runs measure the tail and achieved throughput
under matched client concurrency.

The delayed-upstream route completed 61.5 requests/s at 199.00 ms p95
with the final scheduler, compared with 63.5 requests/s at 195.47 ms p95
in the baseline. The final OpenResty control completed 248.1 requests/s
at 37.13 ms p95. The NeoCloud handler keeps its VM while the upstream
request waits. See the final [CPU](reference-scheduled-cpu-arm64-m5.json)
and [I/O](reference-scheduled-io-arm64-m5.json) archives.

## VM pool size with a slow upstream and shared OpenResty workers

Each pool size ran three matched eight-second trials per profile on the
Apple M5 ARM64 Docker runner. The NeoCloud binary, two Tokio threads, and
2-vCPU, 2-GiB limits stayed fixed. The foreground replay offered 1,200
requests/s across ten apps. During the I/O profile, eight additional clients
continuously called tenant10's delayed HTTP route. OpenResty ran with its
tuned listener and pooled upstream sockets as a control for each pool size.

| Configuration | Successful I/O req/s | I/O p95 | Tenant10 foreground p95 | Other nine apps' p95 |
| --- | ---: | ---: | ---: | ---: |
| NeoCloud, one VM/app | 31.6 | 273.98 ms | 263.06 ms | 0.527 ms |
| NeoCloud, two VMs/app | 63.8 | 186.52 ms | 166.46 ms | 0.476 ms |
| NeoCloud, four VMs/app | 123.5 | 95.22 ms | 71.37 ms | 0.540 ms |
| Tuned OpenResty | 247.0 | 37.75 ms | 0.56 ms | 0.527 ms |

Each cell is the median of the three NeoCloud trials at that pool size or
the nine OpenResty control trials. Every trial had zero response errors and
zero dropped foreground arrivals. The move from two to four VMs raised I/O
throughput by 94% and reduced I/O p95 by 49% at the same CPU allocation.

NeoCloud holds a VM's request gate while the handler awaits the upstream.
A larger pool lets more of the same app's requests make progress while
others wait. Ordinary traffic to tenant10 shares that pool, which is why
its latency changes more than the other nine apps' latency. The CPU-bound
results below show the effect of a larger pool when requests keep the
worker threads busy.

Pass the [one-VM](reference-io-pool-1-arm64-m5.json),
[two-VM](reference-io-pool-2-arm64-m5.json) or
[four-VM](reference-io-pool-4-arm64-m5.json) archive to `report.luau`
for the complete per-app comparison, including the clean trials.

## Shared OpenResty workers under CPU load

These are medians of three matched eight-second trials per profile on the
Apple M5 ARM64 Docker runner. Both runtimes had two vCPUs and 2 GiB of RAM
on the same CPU IDs. Each profile served 1,200 foreground requests/s,
with zero response errors or dropped arrivals.

| Configuration | Nine neighbours' clean p95 | Noisy p95 | Noisy p99 | CPU jobs/s |
| --- | ---: | ---: | ---: | ---: |
| NeoCloud, two VMs/app | 0.388 ms | 54.409 ms | 73.041 ms | 336.4 |
| OpenResty, multi_accept on | 0.458 ms | 0.142 ms | 0.666 ms | 194.2 |
| NeoCloud, one VM/app | 0.462 ms | 3.411 ms | 9.570 ms | 172.2 |
| OpenResty control from the one-VM comparison | 0.484 ms | 0.166 ms | 4.045 ms | 192.8 |

The tuned OpenResty runs showed two distinct levels of CPU pressure. In the
two-VM comparison, OpenResty completed 378 CPU jobs/s in one trial, with
29.09 ms p95 and 57.33 ms p99. In the other two trials, it completed 192–194
CPU jobs/s and kept p99 under 1 ms. The comparison gives both runtimes eight
simultaneous clients. The jobs completed by those clients are an outcome.

An instrumented six-second check counted CPU jobs by Nginx worker. One run
completed 1,128 CPU jobs on one worker and zero on the other. The runs that
worked both CPUs completed about 1,100 jobs on each worker, with neighbour
p99 of 36–65 ms. A separate `reuseport` check distributed jobs in two of
three trials and still put all of them on one worker in the third. Use the
completed job rate alongside latency to interpret the pressure on the node.
[Nginx reuseport option](https://nginx.org/en/docs/http/ngx_http_core_module.html#listen)

On NeoCloud, one VM per app cut neighbour p95 by about 94% and reduced the
noisy app's CPU throughput by about 49%. The setting limits in-flight handler
concurrency for every app on that node. A per-app or per-route admission
limit would target CPU-heavy traffic while preserving I/O concurrency
elsewhere.

The [tuned reference](reference-arm64-m5.json) and the
[one-VM reference](reference-one-vm-arm64-m5.json) include all per-app counts
and percentiles. Pass either file to `scripts/lute.sh run report.luau` from this directory
to rebuild the report. Set `NEIGHBOR_OPENRESTY_TOPOLOGY=shared` and
`NEIGHBOR_DURATION=8` to repeat the reference.

## Historical OpenResty listener defaults

Three matched 8-second trials ran in the ARM64 Docker VM with 256 foreground
load-generator VUs. Each app received 88–178 requests/s in the clean runs.
Latencies below are medians of the three trial percentiles. Error and drop
counts are totals across the three trials.

| Runtime | Scenario | Foreground req/s | Nine neighbours p95 | Nine neighbours p99 | Foreground errors | Dropped arrivals |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| NeoCloud | Ten busy apps | 1,200 | 0.474 ms | 1.290 ms | 0 | 0 |
| NeoCloud | CPU-heavy tenant10 | 1,200 | 53.010 ms | 70.208 ms | 0 | 0 |
| OpenResty | Ten busy apps | 1,200 | 0.471 ms | 1.147 ms | 0 | 0 |
| OpenResty | CPU-heavy tenant10 | 1,200 | 48.511 ms | 1,032.674 ms | 0 | 4 |

All nine neighbours slowed. Their individual p95s were 49–57 ms on NeoCloud
and 40–49 ms on OpenResty. The CPU-heavy endpoint completed 339 and 378
requests/s respectively. NeoCloud's neighbour p99 ranged from 68–75 ms
across the noisy trials. OpenResty's ranged from 790–1,201 ms.

In an earlier three-trial run with 128 foreground VUs and 12-second trials,
OpenResty recorded 79 dropped arrivals and a median noisy p99 of 84 ms.
At 256 VUs it recorded four dropped arrivals. A separate six-second check
with 256 VUs had zero drops and a noisy OpenResty p99 of 786 ms. The longer
tails emerged in the runs that let more requests remain outstanding.

The [untuned reference](reference-untuned-arm64-m5.json) archives the
original connection-admission measurements.
