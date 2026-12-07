---
type: design
status: VERIFIED
---

# Compare one NeoCloud node with one OpenResty worker

Use OpenResty as the reference for four apps on a resource-constrained Docker deployment. Give each runtime two vCPUs and 2 GiB of RAM on the same isolated CPU pair. NeoCloud uses two Tokio worker threads and its normal per-app VM pool. OpenResty serves the four handlers with two Nginx workers, multi_accept enabled, LuaJIT enabled and normal upstream connection reuse. App isolation and VM lifecycle differ between the two.

The host should pass the received HTTP body and headers through to the request handle without copying the entire body or materializing unused header strings. Hashing an immutable Luau string should read its existing bytes, including binary inputs. Compare opt-in multiplexed HTTP with serial execution using identical backend operations and resource limits.

## Acceptance criteria

- Deploy four separate NeoCloud apps and configure four equivalent Lua handlers in OpenResty. Preflight every route and compare HTTP status and JSON payloads.
- Exercise a warm mix of four apps over keep-alive HTTP/1.1: HTTP routing and JSON, one PostgreSQL read, one Redis-compatible cache read, and one DynamoDB GetItem against LocalStack. Include a small HTTP response and a roughly 1 KiB JSON request in the first app. Use the same separately capped backing services and seed data for each runtime. Report each app separately as well as the mixed total. For PostgreSQL, measure transaction setup together with the query and retain the app login, transaction-local schema, statement timeout and four-connection cap.
- In the HTTP app, fetch a shared large upstream JSON document and return two small fields. Use pooled HTTP on both sides. Compare NeoCloud’s selective response path with the published OpenResty-compatible lua-rapidjson DOM projection by default. Keep a full-document comparison using OpenResty’s bundled CJSON and NeoCloud’s full-document path. Verify that both modes return the same fields and that the selective OpenResty decoder rejects a malformed unused subtree and a missing requested field. Record both decoder modes in trial metadata and require matching modes for projection and mixed baselines. Preserve full input validation, the response size limit, cancellation and one-shot reads for selective parsing.
- Serialize NeoCloud JSON response handles directly from the referenced document, preserving the same bytes and the null response for a stale handle. Keep the VM heap cap and call budget. Apply TCP_NODELAY to accepted requests and record the worker, VM and backend limits used for each trial.
- Load NeoCloud's AWS client from a pinned `flying-dice/neoc-vnd-aws` release. Publish the AWS JSON client independently and verify its SigV4 request against a known vector and its DynamoDB GetItem against LocalStack. Keep transport asynchronous through NeoC's existing `@neoc/http`. A VM may reuse HTTP/1.1 connections to the same origin for fetches after the complete response body has been read. Bound idle sockets per VM, keep custom trust stores separate, preserve timeouts and cancellation, and retry on a fresh socket only when the old socket accepted none of the request.
- At a common offered request rate, record successful requests per second, dropped arrivals, HTTP errors and p50, p95 and p99 end-to-end latency. Under a separate fixed-concurrency load report achieved throughput and latency without calling that figure a service-level capacity. Record the maximum observed latency for each route so a rare stall remains visible when the request succeeds.
- Record runtime versions, image provenance, CPU allocation, workload parameters and repeat results. Verify the running four-app OpenResty configuration enables multi_accept and save the effective setting alongside the samples. Keep the harness in the repository so the benchmark can be repeated as NeoCloud changes.
- Keep timestamped summaries for repeated comparisons. Support an opt-in regression comparison against a previously recorded run with an explicit tolerance. Establish a baseline on the same runner before enforcing a threshold.

## GitHub Actions regression check

- Route regression measurements to the dedicated Linux runner labelled `neoc-performance`. Serialize the jobs and run trusted code from `main`. Calibration runs collect a candidate baseline without grading it. Keep push-triggered grading disabled until the dedicated runner and its baseline are configured.
- Allow manual calibration and regression checks on the standard GitHub-hosted Ubuntu 24.04 x64 runner from `main`. Pin each runtime to the same two vCPUs with 2 GiB, place the load generator on its own vCPU, and run the separately capped backing services together on the fourth vCPU. Record the hosted runner image, source revision, and CPU and memory limits with its samples. Grade the hosted comparison against a separate reference from that runner profile. Fail explicitly when a manual check has no reference, and enable push-triggered hosted checks after calibration.
- Retain raw trials and provenance as Actions artifacts, including when a comparison fails. When a request fails validation, record the route and HTTP status, finish the paired trials and fail the report. Report warm mixed throughput and per-case p95 and p99 in the job summary. Use two VMs per app with eight HTTP requests per VM for the dedicated run. Compare only samples with the same HTTP concurrency. Grade NeoCloud mixed p95, throughput, and DynamoDB p99 against that runner's baseline. Report changes in the OpenResty control alongside the candidate.
- Require matching trial modes, workloads, repetitions and measured routes when grading. Check NeoCloud's absolute results and its throughput and scored tail-latency ratios to the paired OpenResty control. Flag changes in OpenResty's results in the report. For latency checks, allow the larger of the configured percentage or 0.1 ms.
- When the hosted CPU model or OpenResty control changes, run the immutable NeoCloud reference revision on the candidate runner with the same OpenResty image, backing-service images and trial settings. Preserve both comparisons. Require a stable control in the replay before attributing a slowdown to the candidate. Use the dedicated job for automatic service grading once its reference is present.
- For the separate hosted platform API measurements, preserve the accepted fixture and repeat the immutable NeoCloud baseline revision on the candidate runner when the host CPU model or OpenResty control changes. Keep both raw samples and the historical comparison. Treat OpenResty drift on the same runner as inconclusive before attributing a regression to NeoCloud.
- Diagnose DynamoDB using matched runs at two VM pool sizes, an OpenResty control with upstream socket reuse toggled, and an increased LocalStack CPU budget. Keep the production-shaped reference on the default VM pool and one LocalStack CPU. Document observed costs separately from suspected causes.

The two-CPU benchmark, selective upstream reads and both fixed-load modes were verified locally. The hosted calibration completed all twelve trials with zero invalid responses and zero dropped arrivals. The hosted snapshot passed the regression report. The dedicated grading job requires an assigned runner and its own calibration. [Hosted calibration and source receipt](../../../../_docs/performance/log/2026-12-04-calibrate-the-two-cpu-service-benchmark.md)

## Related

- [Benchmark harness, reference samples and regression comparison](../../benchmarks/openresty/README.md)
- [Run one node with no external services](../stories/001-run-one-node-with-no-external-services.md)
- [Keep an app within limits](../stories/033-keep-an-app-within-limits.md)
- [Reach an app by path or by its own host name](../stories/035-reach-an-app-by-path-or-by-its-own-host-name.md)

## Operator diagnostics

- An operator can opt a node into request tracing and inspect one app invocation across VM admission, handler execution, database work and outbound HTTP connection and response phases. Attribute failures and overlapping requests to their own trace. Record app identity and phase timing without request bodies, headers, SQL text or URLs.
- A local diagnostic replay retains representative healthy traces and prioritizes errors and slow traces with bounded buffering. It saves queryable traces and resource measurements alongside k6 results, including when the workload fails. Routine benchmarks run with tracing disabled.
- An operator can collect a native CPU stack profile, inspect Rust and Luau symbols, and distinguish sampled CPU hotspots from wall time spent waiting. Verify the workflow against a real node and the existing workloads.
- On macOS an operator can save a native heap graph for a reproducible command and inspect retained allocations after the process exits.

The four-app replay exported 513 retained requests, including HTTP body-read timeouts and DynamoDB connection-phase timeouts. The ten-app CPU replay exported 271 requests across all ten apps with VM turn-wait and cgroup measurements. The I/O replay exported 153 requests. Perfetto read all 83 spans in the mixed replay’s portable timeline. A controlled HTTP 500 exercised the export allowlist with binding spans enabled and disabled. Native CPU sampling resolved Luau and Rust frames, and the macOS heap capture reopened after process exit. These are diagnostic runs. The performance baseline comes from the uninstrumented harness. See the [operator guide](../../benchmarks/diagnostics/README.md).

## OpenResty comparator selection

Use the public OpenResty, NGINX or bundled LuaJIT API when it provides the required operation. Otherwise research a published OpenResty-compatible module, cite its upstream API, and exercise that module through its supported interface. Identify external backends, mocks, configuration and missing semantics. A hand-written substitute or an untested module cannot establish comparable performance.

Assess feature coverage separately from timing. Record the exact matched operation, remaining differences, measurement provenance and the direction of the performance ratio. Mark changed or unmeasured comparators pending until a correctness-checked paired run measures them.

Use the pinned release of PGMQ through pgmoon for the OpenResty PostgreSQL queue control. Seed one queue, send an immediate message, read it with a visibility timeout, and acknowledge it in the transaction that records its result. Validate the same message ID at the client before timing. Keep the shared PostgreSQL service and 500 ms poll interval. Record the PGMQ source and checksum with the fixture. The earlier SQL queue samples describe their original fixture. The selective four-app and PGMQ platform controls passed preflight and completed their hosted calibrations. [Checks and raw evidence](../../../../_docs/performance/log/2026-12-05-openresty-service-controls.md)
