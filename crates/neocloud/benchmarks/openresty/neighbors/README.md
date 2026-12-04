# Ten apps and one noisy neighbour

This is a single-node interference test. It uses the same 2-vCPU, 2-GiB
worker allocation as the [four-app benchmark](../README.md). NeoCloud uses
two worker threads and its default two Luau VMs per app. OpenResty runs
two Nginx workers with LuaJIT and pooled Redis connections. Valkey runs
on a different CPU from the workers and the load generator.

Ten separately deployed NeoCloud apps and ten equivalent OpenResty app
routes serve the same operations. The seeded trace chooses each app with
weights `4, 4, 3, 3, 3, 2, 2, 2, 2, 2`, then picks a small status GET (45%),
a 1 KiB JSON POST (35%), or a Valkey GET (20%). Defaults give each app an
expected 89–178 foreground requests per second. Each pair uses the same
seed and 1,200 offered foreground requests per second.

The noisy phase adds eight continuously active clients requesting SHA-256
of 16 MiB of data from tenant10. The foreground trace stays in place, including
ordinary traffic to tenant10. NeoCloud uses `lib:hash` and OpenResty uses
`lua-resty-openssl`. Both return the same checked digest. The extra traffic is
closed loop, so its actual throughput is an outcome. Foreground request
arrivals are open loop. [k6 constant-arrival-rate](https://grafana.com/docs/k6/latest/using-k6/scenarios/executors/constant-arrival-rate/)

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

## Apple M5 reference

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

The [raw reference](reference-arm64-m5.json) includes app-level counts and
percentiles. Rebuild its report with `python3 report.py reference-arm64-m5.json`
from this directory. Set `NEIGHBOR_DURATION=8` to repeat the reference profile.
