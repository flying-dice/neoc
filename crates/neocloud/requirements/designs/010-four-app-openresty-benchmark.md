---
type: design
status: VERIFIED
---

# Compare one NeoCloud node with one OpenResty worker

Use OpenResty as the reference for four apps on a resource-constrained Docker worker. Run one NeoCloud node and one OpenResty worker with the same one-vCPU and memory limits. NeoCloud uses its default two VMs per app and one Tokio worker thread. OpenResty serves four Lua handlers in one worker. App isolation and VM lifecycle differ between the two.

## Acceptance criteria

- Deploy four separate NeoCloud apps and configure four equivalent Lua handlers in OpenResty. Preflight every route and compare HTTP status and JSON payloads.
- Exercise a warm mix of four apps over keep-alive HTTP/1.1: HTTP routing and JSON, one PostgreSQL read, one Redis-compatible cache read, and one DynamoDB GetItem against LocalStack. Include a small HTTP response and a roughly 1 KiB JSON request in the first app. Use the same separately capped backing services and seed data for each runtime. Report each app separately as well as the mixed total.
- Load NeoCloud's AWS client from a pinned `flying-dice/neoc-vnd-aws` release. Publish the AWS JSON client independently and verify its SigV4 request against a known vector and its DynamoDB GetItem against LocalStack. Keep transport asynchronous through NeoC's existing `lib:http`.
- At a common offered request rate, record successful requests per second, dropped arrivals, HTTP errors and p50, p95 and p99 end-to-end latency. Under a separate fixed-concurrency load report achieved throughput and latency without calling that figure a service-level capacity.
- Record runtime versions, image provenance, CPU allocation, workload parameters and repeat results. Keep the harness in the repository so the benchmark can be repeated as NeoCloud changes.
- Keep timestamped summaries for repeated comparisons. Support an opt-in regression comparison against a previously recorded run with an explicit tolerance. Establish a baseline on the same runner before enforcing a threshold.

## GitHub Actions regression check

- Route recorded measurements to the dedicated Linux runner labelled `neoc-performance`. Serialize the jobs and run trusted code from `main`. Calibration runs collect a candidate baseline without grading it. Keep push-triggered grading disabled until the dedicated runner and its baseline are configured.
- Retain raw trials and provenance as Actions artifacts, including when a comparison fails. Report warm mixed throughput and per-case p95 and p99 in the job summary. Grade NeoCloud mixed p95, throughput, and DynamoDB p99 against that runner's baseline. Report changes in the OpenResty control alongside the candidate.
- Diagnose DynamoDB using matched runs at two VM pool sizes, an OpenResty control with upstream socket reuse toggled, and an increased LocalStack CPU budget. Keep the production-shaped reference on the default two-VM pool and one LocalStack CPU. Document observed costs separately from suspected causes.

The benchmark runs locally and GitHub-hosted validation has passed. The grading job requires an assigned dedicated runner and a calibration from that runner.

## Related

- [Benchmark harness, reference samples and regression comparison](../../benchmarks/openresty/README.md)
- [Run one node with no external services](../stories/001-run-one-node-with-no-external-services.md)
- [Keep an app within limits](../stories/033-keep-an-app-within-limits.md)
- [Reach an app by path or by its own host name](../stories/035-reach-an-app-by-path-or-by-its-own-host-name.md)
