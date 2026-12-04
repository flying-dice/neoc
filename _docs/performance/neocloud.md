# Reading NeoCloud service benchmarks

Read valid responses, throughput and tail latency together. In a warm four-app soak at 32 concurrent clients, NeoCloud served **2,911 valid requests/s** with a **63.95 ms p99**. Tuned OpenResty served **2,380/s** with a **61.60 ms p99**. Both recorded zero invalid responses and zero dropped arrivals. Each runtime had two vCPUs and 2 GiB on the same Docker host. These are medians of three 60-second trials on an Apple M5.

Payload shape matters. When you need only a few top-level fields in a large upstream JSON object, use `response:json_fields({ "id", "state" })` on a `lib:http` response, then read them with `:get()`. This keeps the full document out of Luau tables. The route that reads two fields from a 604,292-byte document has its own measurements, as does the signed DynamoDB GetItem against LocalStack. Their timings answer different questions.

For a deployment decision, replay your route mix and arrival rate, and include cold loads separately if they matter to your callers. The ten-app noisy-neighbour fixture also measures the p99 of the other nine apps.

[Journal: diagnosing a timeout after the bytes arrived](log/2026-12-04-time-at-the-runtime-boundary.md) · [Service results and reproduction commands](../../crates/neocloud/benchmarks/openresty/platform-throughput.md)
