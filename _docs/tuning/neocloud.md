# Tuning concurrent HTTP requests

Start with the source of the wait. If an app spends most of a request waiting on an upstream service, it can admit another HTTP handler to the same VM while the first is suspended. In the app’s `neocloud.json`, try `"http_concurrency": 8` and replay the same traffic. The default is one admitted HTTP request per VM. The allowed range is 1–32. Keep request state in handler-local variables because handlers can interleave across yields.

`NEOCLOUD_POOL_SIZE` controls a different resource. Its default is two VMs **per loaded app per node**. Ten loaded apps at the default have twenty app VMs on that node. Increasing the pool duplicates per-VM module state and adds memory cost. CPU-heavy handlers still share the node’s CPU budget. Cron, queue and export handlers take exclusive access to a VM.

Measure successful throughput, errors, and the p99 latency of the *other* apps alongside the busy app’s throughput. In the two-vCPU test, admitting eight HTTP requests per VM increased the noisy app’s delayed fetches from 61.5/s on the earlier serial reference to 246.7/s. That result is a reason to test concurrency on I/O-heavy routes.

[Journal: choosing the unit of work](log/2026-12-04-choose-the-unit-of-work.md) · [Ten-app benchmark and topology](../../crates/neocloud/benchmarks/openresty/neighbors/README.md)
