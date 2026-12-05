# NeoCloud and OpenResty service comparisons

NeoCloud and OpenResty perform the same tested HTTP, PostgreSQL, Valkey and DynamoDB operations. The differences depend on the workload. At 400 offered requests/s, NeoCloud's mixed p99 was **3.24 ms** and OpenResty's was **8.43 ms**. At 32 concurrent clients, the runtimes completed **1,773** and **1,814** requests/s respectively, and NeoCloud's mixed p99 was **1.51×** OpenResty's. Both served every request with a valid response in these trials. [Four-app calibration](log/2026-12-04-calibrate-the-two-cpu-service-benchmark.md)

The PostgreSQL queue and ten-app CPU controls changed to PGMQ and bundled `resty.sha256`. The new controls passed local preflight. Earlier queue and CPU timings describe the superseded controls. The platform lane and both neighbour gates require fresh hosted calibration because their fixture identities changed. [Comparator audit and verification](log/2026-12-05-openresty-service-controls.md)

- [Feature coverage](#feature-coverage)
- [Four-app HTTP service](#four-app-http-service)
- [Platform API timing](#platform-api-timing)
- [Ten-app interference](#ten-app-interference)
- [Further feature comparisons](#further-feature-comparisons)

## Feature coverage

| Workload | OpenResty implementation | Scope of the match |
| --- | --- | --- |
| Small JSON GET and 1 KiB JSON POST | NGINX path routing, `ngx.req` and bundled CJSON | Warm app handlers return equivalent small responses. NeoCloud revision routing and response handles have separate acceptance checks. [NGINX routing](https://nginx.org/en/docs/http/ngx_http_core_module.html#location) · [ngx_lua API](https://github.com/openresty/lua-nginx-module) · [CJSON](https://github.com/openresty/lua-cjson) |
| Upstream JSON projection | Pooled `lua-resty-http` and bundled CJSON | Both fetch the same 604,292-byte body and return the same two fields. OpenResty decodes the full document. NeoCloud can select and retain only those fields while validating the whole document. [HTTP client](https://github.com/ledgetech/lua-resty-http) · [CJSON](https://github.com/openresty/lua-cjson) |
| PostgreSQL query and durable scalar KV | `pgmoon` on the same PostgreSQL service | One indexed SQL read and one scalar KV put/get pair. The SQL route uses a seeded schema with four pooled connections per OpenResty worker. NeoCloud keeps four per app per node and applies app login, transaction-local schema and statement timeout. The KV pair uses separate namespaces. [pgmoon](https://github.com/leafo/pgmoon) |
| Valkey cache | Bundled `lua-resty-redis` | Both read the same seeded key. NeoCloud's default PostgreSQL adapter, switchover and remaining commands have separate acceptance checks. [Redis client](https://github.com/openresty/lua-resty-redis) |
| DynamoDB GetItem | Kong `lua-resty-aws` 1.7.3 with its generated `DynamoDB:getItem` and SigV4 signer | Both retrieve the same seeded item from LocalStack using signed pooled HTTP. NeoCloud uses pinned `neoc-vnd-aws` with `lib:http`. The fixture covers warm HTTP/1.1 against the emulator. [Kong SDK API](https://kong.github.io/lua-resty-aws/classes/AWS.html) · [NeoCloud's AWS module](https://github.com/flying-dice/neoc-vnd-aws) · [Fixture](../../crates/neocloud/benchmarks/openresty/README.md) |
| Environment and node label | NGINX `env` and LuaJIT `os.getenv` | Both read the same configured text. Node coordination, secret precedence, encrypted storage and revocable grants have separate acceptance checks. [NGINX env directive](https://nginx.org/en/docs/ngx_core_module.html#env) |
| PostgreSQL queue | `pgmoon`, PGMQ 1.10.0 and `ngx.timer.every` | Both enqueue an immediate message and poll every 500 ms. The client verifies that the consumer committed the matching result. PGMQ's visibility timeout and acknowledgement supply the queue primitives. NeoCloud's retries, dead-letter handling and maximum supported delay have separate acceptance checks. [PGMQ SQL API](https://pgmq.github.io/pgmq/api/sql/functions/) · [OpenResty timer API](https://github.com/openresty/lua-nginx-module#ngxtimerevery) |
| Single scheduled callback | `ngx.timer.at`, with the same UTC minute and shared PostgreSQL timestamp | Both invoke one callback at a given UTC minute and leave one committed row. The OpenResty fixture schedules the minute directly. NeoCloud interprets a manifest cron expression and claims the occurrence across nodes. [OpenResty timer API](https://github.com/openresty/lua-nginx-module#ngxtimerat) |
| Ten warm apps | Dedicated LuaJIT worker pools, NGINX ingress, bundled `resty.sha256` for CPU and `lua-resty-http` for delayed I/O | Both check the hash or delayed upstream response and measure the effect on foreground requests. Process isolation and the ingress proxy hop differ from NeoCloud's in-process VM pools. [SHA-256 API](https://github.com/openresty/lua-resty-string/blob/master/lib/resty/sha256.lua) · [Fixture](../../crates/neocloud/benchmarks/openresty/neighbors/README.md) |

The feature inventory maps each timed subset to product acceptance criteria and identifies the remaining checks. [Story coverage](../../crates/neocloud/benchmarks/features/references/coverage.csv) · [Comparison definitions](../../crates/neocloud/benchmarks/features/features.json)

## Four-app HTTP service

GitHub-hosted Ubuntu 24.04 x64, Intel Xeon 6975P-C. The tests alternated runtimes on the same two vCPUs and 2 GiB. PostgreSQL, Valkey, LocalStack and the upstream JSON server shared a third vCPU. k6 had its own vCPU. Each cell reports the median of three 12-second trial percentiles in milliseconds. The final columns divide NeoCloud p99 by OpenResty p99. Values below 1 mean lower NeoCloud latency. [Raw trials and environment](../../crates/neocloud/benchmarks/openresty/reference-github-hosted.json)

| Route | 400/s NeoCloud p95 / p99 | 400/s OpenResty p95 / p99 | p99 ratio | 32 clients NeoCloud p95 / p99 | 32 clients OpenResty p95 / p99 | p99 ratio |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Mixed | 2.68 / 3.24 | 6.25 / 8.43 | 0.38× | 81.01 / 96.62 | 45.43 / 64.09 | 1.51× |
| Small JSON GET | 0.24 / 0.54 | 0.17 / 0.52 | 1.05× | 1.18 / 2.22 | 11.00 / 13.16 | 0.17× |
| 1 KiB JSON POST | 0.28 / 0.64 | 0.20 / 0.33 | 1.94× | 1.53 / 2.18 | 10.97 / 12.67 | 0.17× |
| Upstream JSON projection | 2.00 / 2.89 | 7.16 / 8.58 | 0.34× | 3.34 / 4.58 | 31.21 / 35.70 | 0.13× |
| PostgreSQL indexed read | 0.87 / 1.48 | 4.38 / 5.52 | 0.27× | 2.49 / 4.24 | 18.82 / 36.89 | 0.11× |
| Valkey GET | 0.45 / 0.83 | 1.81 / 2.69 | 0.31× | 1.51 / 2.71 | 16.65 / 19.27 | 0.14× |
| LocalStack DynamoDB GetItem | 3.13 / 4.50 | 8.14 / 9.42 | 0.48× | 94.50 / 110.05 | 61.94 / 80.32 | 1.37× |

Mixed throughput at 32 clients was **0.98×** OpenResty's. The DynamoDB tail was the longest under this load, and the 32-client run measures achieved throughput for this mix. For a handler that uses only a small part of a large upstream JSON object, NeoCloud's `response:json_fields({ "id", "state" })` reads and validates the full document while keeping unused fields out of Luau tables. The table gives the selective-path result. The harness can also replay the fixture with the full-document NeoCloud path. [Workload and reproduction](../../crates/neocloud/benchmarks/openresty/README.md#bridge-and-host-behavior)

In a hosted repeat at the same offered rate, OpenResty's DynamoDB p95 fell 32.7% while NeoCloud's rose 1.0%. The latency ratio rose 50.2% and the gate failed. A later hosted run moved from Intel to AMD, with both runtimes losing about a third of their 32-client throughput. A same-machine replay still found 16.2% variation in OpenResty's overall p95, yielding an inconclusive verdict. The Apple M5 soak with dedicated backing-service CPUs had a different throughput balance, at 2,911 and 2,380 valid requests/s for NeoCloud and OpenResty. Compare only matched runner and fixture profiles. [Hosted control drift](log/2026-12-04-hosted-service-control-drift.md) · [Apple M5 soak](../../crates/neocloud/benchmarks/openresty/platform-throughput.md) · [Request diagnostics](log/2026-12-04-time-at-the-runtime-boundary.md)

## Platform API timing

Warm HTTP client durations on the accepted Intel GitHub platform fixture, in milliseconds. Cron measures from the shared UTC deadline to the database timestamp taken during the callback's INSERT. The harness verifies that exactly one row committed. The ratio is NeoCloud/OpenResty. [Hosted platform trials](../../crates/neocloud/benchmarks/features/references/platform.json) · [Measurement protocol](../../crates/neocloud/benchmarks/features/README.md#run-the-containerized-cli-and-platform-gates)

| Operation | NeoCloud | OpenResty | Ratio | Evidence |
| --- | ---: | ---: | ---: | --- |
| Read environment variable | 0.070 | 0.059 | 1.19× | Hosted |
| Read configured node label | 0.080 | 0.077 | 1.03× | Hosted |
| Durable scalar KV put | 0.359 | 0.213 | 1.68× | Hosted |
| Durable scalar KV get | 0.297 | 0.160 | 1.86× | Hosted |
| Queue submission with PGMQ | 1.106 | 0.750 | 1.47× | Local Apple M5 trial, hosted calibration pending |
| Queue delivery observed with PGMQ | 499.704 | 492.934 | 1.01× | Local Apple M5 trial, hosted calibration pending |
| UTC callback dispatch to database timestamp | 1,177.935 | 0.600 | 1,963× | Hosted, different scheduling policies |

The queue's observed delivery includes both the worker's half-second poll interval and the client's observation interval. The hosted queue comparison in the earlier fixture used handwritten SQL. Its numbers belong to that control. Cron dispatch includes the scheduler's wake phase. The NeoCloud story records that it normally fires about a second into the minute. [Corrected comparator verification](log/2026-12-05-openresty-service-controls.md) · [NeoCloud cron requirements](../../crates/neocloud/requirements/stories/024-run-work-on-a-schedule.md)

## Ten-app interference

The GitHub reference offered 600 foreground requests/s for three paired eight-second trials. Eight extra clients called either the SHA-256 route or the 30 ms delayed upstream. Both runtimes served all foreground traffic without invalid responses or drops. Ratios are NeoCloud/OpenResty. The CPU row records the earlier `lua-resty-openssl` control. The I/O path still uses the same published HTTP client, while the shared fixture fingerprint requires a fresh hosted snapshot. [Hosted evidence and per-app results](../../crates/neocloud/benchmarks/openresty/neighbors/README.md#hosted-regression-check)

| Work from the tenth app | Other nine apps' p99, NeoCloud / OpenResty | p99 ratio | Noisy jobs/s, NeoCloud / OpenResty |
| --- | ---: | ---: | ---: |
| SHA-256 of 16 MiB, earlier CPU control | 22.49 / 3.95 ms | 5.69× | 203.8 / 215.4 |
| SHA-256 of 16 MiB, bundled control | Hosted calibration pending | — | — |
| 30 ms upstream HTTP | 1.74 / 1.44 ms | 1.21× | 262.1 / 262.0 |

A later check flagged six clean per-app p99s and one noisy per-app p95 while the four-app service gate passed. Per-app results show interference that aggregate service results can hide. [Measured ten-app regression](log/2026-12-05-ten-app-tail-regression.md)

## Further feature comparisons

| Feature | Published OpenResty implementation or related primitive | Next matched workload and remaining boundary |
| --- | --- | --- |
| Graceful live deploy and drain | NGINX `HUP` reload drains old workers | Hold an old request open, switch the revision, then verify new requests go to the new revision while the old one finishes. Cluster-wide propagation, grant-aware rollback and retained releases need a separate platform contract. [Reload semantics](https://nginx.org/en/docs/control.html#reconfiguration) |
| Kafka queue adapter | `lua-resty-kafka` producer and basic consumer | Publish and consume the same keyed record with a shared Redpanda configuration. NeoCloud's PostgreSQL offsets and leases, delay tiers, retries and dead letters extend this transport match. [Kafka cosocket client](https://github.com/doujiang24/lua-resty-kafka) |
| Queue retry and recovery | PGMQ delayed send, visibility timeout and archive | Extend the fixture by killing a receiver before acknowledgement and observing redelivery. A matched dead-letter case also requires a common retry schedule and an explicit redrive operation. [PGMQ SQL API](https://pgmq.github.io/pgmq/api/sql/functions/) |
| Cluster cron | `ngx.timer` for local callbacks and published `pg_cron` for scheduled SQL jobs | A `pg_cron` comparison would move scheduling into PostgreSQL. A pair needs to define where the app callback runs and how node loss affects a claimed occurrence. NeoCloud currently skips missed minutes and does not retry a claim lost with its node. [pg_cron design](https://access.crunchydata.com/documentation/pg_cron/latest/) · [NeoCloud cron requirements](../../crates/neocloud/requirements/stories/024-run-work-on-a-schedule.md) |
| App logs, health and ingress limits | Native `ngx.log`, NGINX `access_log` and `limit_req`, and `lua-resty-upstream-healthcheck` | Match a log write to a visible sink, a status probe, or reject-and-recover behaviour under a shared limit. App log retention, adapter installation, authenticated node readiness and per-app VM heap limits are separate contracts. [Access logs](https://nginx.org/en/docs/http/ngx_http_log_module.html) · [Rate limits](https://nginx.org/en/docs/http/ngx_http_limit_req_module.html) · [Health-check module](https://github.com/openresty/lua-resty-upstream-healthcheck) |
| Selective JSON without full Lua table allocation | OPM's `lua-laxjson` streaming client for LuaJIT | A useful pair must match full-document validation, size limits and escaped or duplicate key semantics. This parser advertises relaxed JSON, so equivalence needs testing before timing. [OpenResty Package Manager module](https://opm.openresty.org/package/sjnam/lua-laxjson/) |
| HTTP streaming and WebSockets | Native ngx_lua output and bundled `lua-resty-websocket` | Present on OpenResty. NeoCloud currently lists both outside its product scope. [OpenResty response API](https://github.com/openresty/lua-nginx-module#ngxflush) · [WebSocket module](https://github.com/openresty/lua-resty-websocket) · [NeoCloud scope](../../crates/neocloud/requirements/index.md#out-of-scope) |

NeoCloud's integrated hosting features include bootstrapping PostgreSQL with the node, a release catalog and revision history, per-app module grants, owner-authorized resource URIs, project views, and operator APIs including MCP. OpenResty's worker, networking and Lua APIs supply building blocks for an operator-managed stack. The listed analogues cover their own operations and leave those integrated acceptance scenarios to the product tests. [NeoCloud requirements](../../crates/neocloud/requirements/index.md) · [OpenResty components](https://openresty.org/en/components.html)
