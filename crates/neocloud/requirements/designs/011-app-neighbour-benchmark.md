---
type: design
status: VERIFIED
---

# Measure interference between apps

Compare one 2-vCPU, 2-GiB NeoCloud node with one OpenResty service under the same aggregate budget. Use ten warm apps and the default NeoCloud pool of two VMs per app. The primary OpenResty topology routes to a dedicated two-worker LuaJIT pool for each app. Keep the shared two-worker topology as a throughput reference. Both OpenResty topologies keep pooled upstream sockets, coroutine I/O and `multi_accept`.

## Acceptance criteria

- Deploy ten distinct NeoCloud apps and map the same ten routes in OpenResty. Give all apps a status endpoint, a JSON POST and a cache read from the same separately capped Valkey service, with independent keys.
- Send the same seeded, skewed random sequence of app and operation choices at a common offered rate. Validate the responses and measure the ten healthy apps under ordinary traffic first.
- Keep the foreground traffic unchanged and add eight continuously active clients to the tenth app. Each additional request hashes the same 16 MiB of data on both runtimes. Use the bundled OpenResty `resty.sha256` incremental API and verify the digest before measurement. Measure the other nine apps separately from the noisy app.
- Report successful foreground requests, errors, dropped arrivals, and per-app p50, p95 and p99. Show the change in p95 for the nine unaffected routes as a group and identify the worst-hit app. Report the actual noisy throughput separately.
- Alternate runtime order across repeats. Record runtime resource limits, traffic settings and raw metrics. Treat the single-node test as evidence for local CPU interference. Shared-service and multi-node interference need separate measurements.
- Repeat both profiles with one NeoCloud VM per app using the same resource and load-generator settings. Report the neighbour latency and noisy app throughput trade-off. Keep the reference at the two-VM runtime default and retain the untuned OpenResty measurements as history.
- Add a profile where tenant10's eight extra clients fetch from a dedicated HTTP fixture that waits 30 ms per request. Compare one, two and four VMs per app with the same runtime resource limits, app mix, client concurrency and foreground rate. Check the upstream response content and record successful I/O requests per second, I/O p95, and the latency and errors of foreground traffic. Use the OpenResty I/O runs as a control.
- Repeat the CPU and I/O profiles with isolated OpenResty app pools and one ingress. Verify that each ingress route reaches the assigned app pool and include the ingress and every OpenResty worker in the same container resource cap. Label the topology in the raw results. Report the differences in process boundaries, request scheduling and warm deployment lifecycle so the results can be interpreted at the correct level of isolation.
- Recheck the CPU profile after introducing cooperative Luau scheduling. Compare the healthy apps' p99 together with completed CPU jobs/s against the same NeoCloud configuration before the change. Recheck the clean and I/O profiles for overhead at the same two-worker, two-VM allocation.
- Compare cooperative scheduling with Tokio's default I/O polling interval and a shorter interval. Keep the shorter interval if it reduces CPU-profile neighbour latency while preserving clean and I/O service.
- On the four-CPU hosted GitHub profile, calibrate the isolated CPU and HTTP I/O workloads separately. Give the active runtime two CPUs and 2 GiB, k6 one CPU, and backing services one shared CPU. Retain the measured `main` revision, runner profile, fixture hashes and raw trials for each calibration. Reject invalid responses or dropped arrivals. Check every app's foreground p95, p99 and completed work, along with the completed noisy work and OpenResty control, against the matching accepted calibration.
- When the hosted CPU model changes or OpenResty drifts, replay the immutable accepted NeoCloud revision in the candidate job using the same workload, allocation and control images. Keep the historical comparison and both new sets of raw trials. If the new OpenResty trials still disagree beyond the control tolerance, report the result as inconclusive. Identify a NeoCloud regression only when the comparable control is stable.

## Results

The hosted calibration with bundled `resty.sha256` completed both profiles without invalid responses or dropped arrivals. [Current comparison and evidence](../../../../_docs/performance/neocloud.md#ten-app-interference)

Earlier local results used the fixture and hardware recorded with each trial.

- Verified ten app responses and matching SHA-256 outputs on each runtime.
- The tuned reference and one-VM repeat each used three matched trials with
  256 load-generator VUs. Both runtimes served 1,200 foreground requests/s
  with zero response errors and zero dropped arrivals. Docker reported two
  vCPUs and 2 GiB for each worker container.
- The one-VM tuning lowered the NeoCloud neighbours' noisy p95 from 54.41 ms
  to 3.41 ms and lowered the noisy app's throughput from 336 to 172 jobs/s.
- The historic reference used OpenResty's default listener configuration.
  With `multi_accept on`, the original second-scale tail disappeared. The
  tuned runs report per-trial noisy throughput because it varied materially.
- In three matched HTTP I/O trials per pool size, one, two and four VMs
  served 31.6, 63.8 and 123.5 successful extra requests/s, respectively.
  Moving from two to four lowered I/O p95 from 186.52 ms to 95.22 ms. The
  aggregate p95 for the other nine apps stayed under 0.55 ms across the
  per-setting medians.
  The nine OpenResty control trials had a median of 247.0 extra requests/s.
- With dedicated two-worker OpenResty app pools, the other nine apps'
  median CPU-profile p99 was 6.89 ms for OpenResty and 76.54 ms for NeoCloud.
  The two runtimes completed 367.9 and 336.2 hash jobs/s, respectively.
  In the I/O profile the extra clients completed 254.0 and 63.5 requests/s,
  respectively. Both runtimes served 1,200 foreground requests/s with zero
  response errors and zero dropped arrivals in both profiles.
- Cooperative HTTP scheduling reduced NeoCloud's median CPU-profile
  neighbour p99 to 40.49 ms. Shorter Tokio socket and timer polling brought
  it to 11.70 ms. The final run completed 279.0 NeoCloud hash jobs/s and
  285.0 OpenResty hash jobs/s while serving 1,200 foreground requests/s on
  both runtimes with zero response errors or dropped arrivals.

[Benchmark harness and per-app measurements](../../benchmarks/openresty/neighbors/README.md)
