# Reading NeoCloud service benchmarks

Read valid responses, throughput and tail latency together. At 400 offered requests/s on GitHub-hosted Linux, NeoCloud's four-app p99 was **3.24 ms** and tuned OpenResty's was **8.43 ms**. At 32 concurrent clients, NeoCloud served **1,773 valid requests/s** with a **96.62 ms p99**, and OpenResty served **1,814/s** with a **64.09 ms p99**. Both served valid responses for every request with zero drops. Both had two vCPUs and 2 GiB. The backing services shared one vCPU. [GitHub calibration and raw trials](log/2026-12-04-calibrate-the-two-cpu-service-benchmark.md)

In the first hosted repeat, OpenResty's DynamoDB p95 fell 32.7% at the same offered rate. NeoCloud's p95 on that route rose 1.0%, and the ratio to the control rose 50.2%, which failed the gate. The repeat leaves the control drift unresolved. [Adverse repeat and raw trials](log/2026-12-04-hosted-service-control-drift.md)

The earlier Apple M5 soak used dedicated CPUs for the backing services and three 60-second trials. At 32 concurrent clients, NeoCloud served **2,911 valid requests/s** with a **63.95 ms p99**, and tuned OpenResty served **2,380/s** with a **61.60 ms p99**. Both recorded zero invalid responses and dropped arrivals. [Local soak and reproduction commands](../../crates/neocloud/benchmarks/openresty/platform-throughput.md)

Payload shape matters. When you need only a few top-level fields in a large upstream JSON object, use `response:json_fields({ "id", "state" })` on a `lib:http` response, then read them with `:get()`. This keeps the full document out of Luau tables. The route that reads two fields from a 604,292-byte document has its own measurements, as does the signed DynamoDB GetItem against LocalStack. Their timings answer different questions.

For a deployment decision, replay your route mix and arrival rate, and include cold loads separately if they matter to your callers. The ten-app noisy-neighbour fixture also measures the p99 of the other nine apps.

[Journal: diagnosing a timeout after the bytes arrived](log/2026-12-04-time-at-the-runtime-boundary.md) · [Service results and reproduction commands](../../crates/neocloud/benchmarks/openresty/platform-throughput.md)

For asynchronous work, measure when another client can see the result. In the hosted queue benchmark, median submission took 0.75 ms on NeoCloud and 0.48 ms on OpenResty. Both workers polled every 500 ms. The client observed the committed result after 495 ms and 491 ms respectively. The cron benchmark measures a different interval, from the UTC deadline through callback completion and database commit. [Platform trials](../../crates/neocloud/benchmarks/features/references/platform.json) · [Workload definitions](../../crates/neocloud/benchmarks/features/README.md)
