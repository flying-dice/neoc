# NeoCloud and OpenResty service comparisons

NeoCloud and OpenResty perform the same tested HTTP, PostgreSQL, Valkey and DynamoDB operations. At 400 offered requests/s, NeoCloud's mixed p99 was **3.36 ms** and OpenResty's was **4.81 ms**. At 32 concurrent clients, the runtimes completed **1,761** and **1,791** requests/s, with mixed p99 of **96.17 ms** and **98.72 ms**. Both served valid responses with zero drops. [Accepted four-app calibration](https://github.com/flying-dice/neoc/actions/runs/47464923789/job/145499325602)

The accepted controls use RapidJSON for selective projection, PGMQ for the PostgreSQL queue and bundled `resty.sha256` for ten-app CPU work. Earlier projection, mixed service, queue and CPU measurements describe their original controls. [Comparator audit and verification](log/2026-12-05-openresty-service-controls.md)

- [Feature coverage](#feature-coverage)
- [Four-app HTTP service](#four-app-http-service)
- [Platform API timing](#platform-api-timing)
- [Ten-app interference](#ten-app-interference)
- [Further feature comparisons](#further-feature-comparisons)

## Feature coverage

| Workload | OpenResty implementation | Scope of the match |
| --- | --- | --- |
| Small JSON GET and 1 KiB JSON POST | NGINX path routing, `ngx.req` and bundled CJSON | Warm app handlers return equivalent small responses. NeoCloud revision routing and response handles have separate acceptance checks. [NGINX routing](https://nginx.org/en/docs/http/ngx_http_core_module.html#location) · [ngx_lua API](https://github.com/openresty/lua-nginx-module) · [CJSON](https://github.com/openresty/lua-cjson) |
| Upstream JSON projection | Pooled `lua-resty-http` and `lua-rapidjson` 0.7.2 | Both fetch the same 604,292-byte body, validate it and return the same two fields without building Lua tables for unused values. OpenResty builds a native DOM and uses JSON Pointer. NeoCloud skips unused values during deserialization. A full-document mode exercises bundled CJSON. [HTTP client](https://github.com/ledgetech/lua-resty-http) · [Lua binding](https://github.com/xpol/lua-rapidjson/tree/v0.7.2) |
| PostgreSQL query and durable scalar KV | `pgmoon` on the same PostgreSQL service | One indexed SQL read and one scalar KV put/get pair. The SQL route uses a seeded schema with four pooled connections per OpenResty worker. NeoCloud keeps four per app per node and applies app login, transaction-local schema and statement timeout. The KV pair uses separate namespaces. [pgmoon](https://github.com/leafo/pgmoon) |
| Valkey cache | Bundled `lua-resty-redis` | Both read the same seeded key. NeoCloud's default PostgreSQL adapter, switchover and remaining commands have separate acceptance checks. [Redis client](https://github.com/openresty/lua-resty-redis) |
| DynamoDB GetItem | Kong `lua-resty-aws` 1.7.3 with its generated `DynamoDB:getItem` and SigV4 signer | Both retrieve the same seeded item from LocalStack using signed pooled HTTP. NeoCloud uses pinned `neoc-vnd-aws` with `@neoc/http`. The fixture covers warm HTTP/1.1 against the emulator. [Kong SDK API](https://kong.github.io/lua-resty-aws/classes/AWS.html) · [NeoCloud's AWS module](https://github.com/flying-dice/neoc-vnd-aws) · [Fixture](../../crates/neocloud/benchmarks/openresty/README.md) |
| Environment and node label | NGINX `env` and LuaJIT `os.getenv` | Both read the same configured text. Node coordination, secret precedence, encrypted storage and revocable grants have separate acceptance checks. [NGINX env directive](https://nginx.org/en/docs/ngx_core_module.html#env) |
| PostgreSQL queue | `pgmoon`, PGMQ 1.10.0 and `ngx.timer.every` | Both enqueue an immediate message and poll every 500 ms. The client verifies that the consumer committed the matching result. PGMQ's visibility timeout and acknowledgement supply the queue primitives. NeoCloud's retries, dead-letter handling and maximum supported delay have separate acceptance checks. [PGMQ SQL API](https://pgmq.github.io/pgmq/api/sql/functions/) · [OpenResty timer API](https://github.com/openresty/lua-nginx-module#ngxtimerevery) |
| Single scheduled callback | `ngx.timer.at`, with the same UTC minute and shared PostgreSQL timestamp | Both invoke one callback at a given UTC minute and leave one committed row. The OpenResty fixture schedules the minute directly. NeoCloud interprets a manifest cron expression and claims the occurrence across nodes. [OpenResty timer API](https://github.com/openresty/lua-nginx-module#ngxtimerat) |
| Ten warm apps | Dedicated LuaJIT worker pools, NGINX ingress, bundled `resty.sha256` for CPU and `lua-resty-http` for delayed I/O | Both check the hash or delayed upstream response and measure the effect on foreground requests. Process isolation and the ingress proxy hop differ from NeoCloud's in-process VM pools. [SHA-256 API](https://github.com/openresty/lua-resty-string/blob/master/lib/resty/sha256.lua) · [Fixture](../../crates/neocloud/benchmarks/openresty/neighbors/README.md) |

The CI lint job publishes an up-to-date `feature-inventory` artifact. Its CSV lists the collected scenarios for each criterion and links the repository evidence for checks performed elsewhere. The committed timing snapshot belongs to its recorded calibration. [Inventory and validation](../../crates/neocloud/benchmarks/features/README.md) · [Timing snapshot](../../crates/neocloud/benchmarks/features/references/coverage.csv)

## Four-app HTTP service

Accepted selective pair on GitHub-hosted Ubuntu 24.04 x64, Intel Xeon 6975P-C. The tests alternated runtimes on the same two vCPUs and 2 GiB. PostgreSQL, Valkey, LocalStack and the upstream JSON server shared a third vCPU. k6 had its own vCPU. Each cell reports the median of three 12-second trial percentiles in milliseconds. The final columns divide NeoCloud p99 by OpenResty p99. Values below 1 mean lower NeoCloud latency. [Raw trials and environment](../../crates/neocloud/benchmarks/openresty/reference-github-hosted.json)

| Route | 400/s NeoCloud p95 / p99 | 400/s OpenResty p95 / p99 | p99 ratio | 32 clients NeoCloud p95 / p99 | 32 clients OpenResty p95 / p99 | p99 ratio |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Mixed | 2.94 / 3.36 | 2.94 / 4.81 | 0.70× | 81.36 / 96.17 | 81.15 / 98.72 | 0.97× |
| Small JSON GET | 0.23 / 0.50 | 0.18 / 0.49 | 1.02× | 1.13 / 2.08 | 3.45 / 5.12 | 0.41× |
| 1 KiB JSON POST | 0.26 / 0.41 | 0.19 / 0.35 | 1.16× | 1.54 / 2.32 | 3.26 / 5.15 | 0.45× |
| Upstream JSON projection | 2.08 / 2.49 | 3.55 / 4.45 | 0.56× | 3.28 / 4.30 | 7.47 / 10.45 | 0.41× |
| PostgreSQL indexed read | 0.94 / 1.57 | 0.77 / 1.63 | 0.96× | 2.44 / 4.06 | 5.76 / 7.93 | 0.51× |
| Valkey GET | 0.45 / 0.79 | 0.39 / 0.77 | 1.02× | 1.48 / 2.61 | 4.48 / 6.45 | 0.40× |
| LocalStack DynamoDB GetItem | 3.27 / 4.40 | 4.73 / 5.56 | 0.79× | 94.57 / 108.68 | 96.42 / 115.92 | 0.94× |

Mixed throughput at 32 clients was **0.98×** OpenResty's. The DynamoDB tail was the longest under this load, and the 32-client run measures achieved throughput for this mix. For a handler that uses only a small part of a large upstream JSON object, NeoCloud's `response:json_fields({ "id", "state" })` reads and validates the full document while keeping unused fields out of Luau tables. The measured OpenResty selective route uses RapidJSON. The full-document pair remains available for both runtimes. [Workload and reproduction](../../crates/neocloud/benchmarks/openresty/README.md#bridge-and-host-behavior)

In a hosted repeat of the earlier full-CJSON fixture at the same offered rate, OpenResty's DynamoDB p95 fell 32.7% while NeoCloud's rose 1.0%. The latency ratio rose 50.2% and the gate failed. A later hosted run moved from Intel to AMD, with both runtimes losing about a third of their 32-client throughput. A same-machine replay still found 16.2% variation in OpenResty's overall p95, yielding an inconclusive verdict. The Apple M5 soak with dedicated backing-service CPUs had a different throughput balance, at 2,911 and 2,380 valid requests/s for NeoCloud and OpenResty. Compare only matched runner and fixture profiles. [Hosted control drift](log/2026-12-04-hosted-service-control-drift.md) · [Apple M5 soak](../../crates/neocloud/benchmarks/openresty/platform-throughput.md) · [Request diagnostics](log/2026-12-04-time-at-the-runtime-boundary.md)

## Platform API timing

Median warm HTTP client durations in milliseconds on the hosted AMD EPYC 7763 runner, with three paired trials. Cron measures from the shared UTC deadline to the database timestamp taken during the callback's INSERT. The harness verifies that exactly one row committed. The ratio is NeoCloud/OpenResty. [Platform calibration](https://github.com/flying-dice/neoc/actions/runs/47464868443/job/145499261889) · [Raw samples](../../crates/neocloud/benchmarks/features/references/platform.json) · [Measurement protocol](../../crates/neocloud/benchmarks/features/README.md#run-the-containerized-cli-and-platform-gates)

| Operation | NeoCloud | OpenResty | Ratio |
| --- | ---: | ---: | ---: |
| Read environment variable | 0.187 | 0.139 | 1.34× |
| Read configured node label | 0.162 | 0.142 | 1.14× |
| Durable scalar KV put | 0.674 | 0.486 | 1.39× |
| Durable scalar KV get | 0.519 | 0.368 | 1.41× |
| Queue submission with PGMQ | 0.851 | 0.848 | 1.00× |
| Queue delivery observed with PGMQ | 500.156 | 492.968 | 1.01× |
| UTC callback dispatch to database timestamp | 1,699.244 | 0.800 | 2,124× |

The queue's observed delivery includes the worker's half-second poll interval and the client's observation interval. Cron dispatch includes the scheduler's wake phase. NeoCloud generally wakes about a second into the minute and checks clustered claims. The OpenResty fixture wakes a single in-process timer at the deadline. [Comparator verification](log/2026-12-05-openresty-service-controls.md) · [NeoCloud cron requirements](../../crates/neocloud/requirements/stories/024-run-work-on-a-schedule.md)

## Ten-app interference

The hosted calibration offered 600 foreground requests/s on Intel Xeon 6975P-C for three paired eight-second trials. Eight extra clients called either the SHA-256 route or the 30 ms delayed upstream. Both runtimes served every foreground arrival with zero invalid responses and drops. The p99 ratio is NeoCloud/OpenResty for the nine apps beside the busy tenth app. [CPU calibration](https://github.com/flying-dice/neoc/actions/runs/47464927964/job/145499392581) · [I/O calibration](https://github.com/flying-dice/neoc/actions/runs/47464927964/job/145499392981) · [Fixture and per-app results](../../crates/neocloud/benchmarks/openresty/neighbors/README.md#hosted-regression-check)

| Work from the tenth app | Clean p99, NeoCloud / OpenResty | Noisy p99, NeoCloud / OpenResty | Noisy p99 ratio | Noisy work/s, NeoCloud / OpenResty |
| --- | ---: | ---: | ---: | ---: |
| SHA-256 of 16 MiB | 1.57 / 1.45 ms | 23.47 / 3.96 ms | 5.93× | 202.4 / 206.2 |
| 30 ms upstream HTTP | 1.40 / 1.71 ms | 1.74 / 1.98 ms | 0.88× | 261.0 / 261.2 |

The CPU trial measures interference while both runtimes complete about 200 hashes/s. With a delayed upstream, they completed about 261 extra requests/s each and the other nine apps had similar p99. An earlier check of the old fixture detected six clean per-app p99s and one noisy per-app p95 outside tolerance. Per-app results expose effects that the nine-app aggregate can hide. [Earlier per-app regression](log/2026-12-05-ten-app-tail-regression.md)

## Further feature comparisons

| Feature | Published OpenResty implementation or related primitive | Next matched workload and remaining boundary |
| --- | --- | --- |
| Graceful live deploy and drain | NGINX `HUP` reload drains old workers | Hold an old request open, switch the revision, then verify new requests go to the new revision while the old one finishes. Cluster-wide propagation, grant-aware rollback and retained releases need a separate platform contract. [Reload semantics](https://nginx.org/en/docs/control.html#reconfiguration) |
| Kafka queue adapter | `lua-resty-kafka` producer and basic consumer | Publish and consume the same keyed record with a shared Redpanda configuration. NeoCloud's PostgreSQL offsets and leases, delay tiers, retries and dead letters extend this transport match. [Kafka cosocket client](https://github.com/doujiang24/lua-resty-kafka) |
| Queue retry and recovery | PGMQ delayed send, visibility timeout and archive | Extend the fixture by killing a receiver before acknowledgement and observing redelivery. A matched dead-letter case also requires a common retry schedule and an explicit redrive operation. [PGMQ SQL API](https://pgmq.github.io/pgmq/api/sql/functions/) |
| Cluster cron | `ngx.timer` for local callbacks and published `pg_cron` for scheduled SQL jobs | A `pg_cron` comparison would move scheduling into PostgreSQL. A pair needs to define where the app callback runs and how node loss affects a claimed occurrence. NeoCloud currently skips missed minutes and does not retry a claim lost with its node. [pg_cron design](https://access.crunchydata.com/documentation/pg_cron/latest/) · [NeoCloud cron requirements](../../crates/neocloud/requirements/stories/024-run-work-on-a-schedule.md) |
| App logs, health and ingress limits | Native `ngx.log`, NGINX `access_log` and `limit_req`, and `lua-resty-upstream-healthcheck` | Match a log write to a visible sink, a status probe, or reject-and-recover behaviour under a shared limit. App log retention, adapter installation, authenticated node readiness and per-app VM heap limits are separate contracts. [Access logs](https://nginx.org/en/docs/http/ngx_http_log_module.html) · [Rate limits](https://nginx.org/en/docs/http/ngx_http_limit_req_module.html) · [Health-check module](https://github.com/openresty/lua-resty-upstream-healthcheck) |
| Server-side HTTP streaming and WebSocket upgrades | Native ngx_lua output and bundled `lua-resty-websocket` | Present on OpenResty. NeoCloud currently lists both server-side operations outside its product scope. [OpenResty response API](https://github.com/openresty/lua-nginx-module#ngxflush) · [WebSocket module](https://github.com/openresty/lua-resty-websocket) · [NeoCloud scope](../../crates/neocloud/requirements/index.md#out-of-scope) |

NeoCloud's integrated hosting features include bootstrapping PostgreSQL with the node, a release catalog and revision history, per-app module grants, owner-authorized resource URIs, project views, and operator APIs including MCP. OpenResty's worker, networking and Lua APIs supply building blocks for an operator-managed stack. The listed analogues cover their own operations and leave those integrated acceptance scenarios to the product tests. [NeoCloud requirements](../../crates/neocloud/requirements/index.md) · [OpenResty components](https://github.com/openresty/openresty/tree/v1.27.1.2)
