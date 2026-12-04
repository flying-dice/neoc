---
type: design
status: VERIFIED
---

# Measure interference between apps

Compare one 2-vCPU, 2-GiB NeoCloud node with one OpenResty instance running two Nginx workers. Use ten warm apps and the default NeoCloud pool of two VMs per app. OpenResty keeps LuaJIT and its regular pooled upstream sockets enabled.

## Acceptance criteria

- Deploy ten distinct NeoCloud apps and map the same ten routes in OpenResty. Give all apps a status endpoint, a JSON POST and a cache read from the same separately capped Valkey service, with independent keys.
- Send the same seeded, skewed random sequence of app and operation choices at a common offered rate. Validate the responses and measure the ten healthy apps under ordinary traffic first.
- Keep the foreground traffic unchanged and add eight continuously active clients to the tenth app. Each additional request hashes the same 16 MiB of data on both runtimes. Measure the other nine apps separately from the noisy app.
- Report successful foreground requests, errors, dropped arrivals, and per-app p50, p95 and p99. Show the change in p95 for the nine unaffected routes as a group and identify the worst-hit app. Report the actual noisy throughput separately.
- Alternate runtime order across repeats. Record runtime resource limits, traffic settings and raw metrics. Treat the single-node test as evidence for local CPU interference. Shared-service and multi-node interference need separate measurements.

## Results

- Verified ten app responses and matching SHA-256 outputs on each runtime.
- Both runtimes served 1,200 foreground requests/s in the three matched
  reference trials. One noisy app raised neighbour p95 from about 0.5 ms
  to 53 ms on NeoCloud and 49 ms on OpenResty.
- Three reference trials used 256 foreground load-generator VUs. NeoCloud had
  zero dropped arrivals and OpenResty had four. Both had zero response errors.
  The initial 128-VU run and a separate 256-VU check tested driver headroom.

[Benchmark harness and per-app measurements](../../benchmarks/openresty/neighbors/README.md)
