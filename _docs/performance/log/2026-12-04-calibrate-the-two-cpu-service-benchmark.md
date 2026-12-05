# 2026-12-04 · Calibrate the two-CPU service benchmark on GitHub

NeoCloud 1.0.0-rc.1 and tuned OpenResty 1.27.1.2 ran alternately on the same two vCPUs with 2 GiB each. The GitHub-hosted Ubuntu 24.04 runner used an Intel Xeon 6975P-C. k6 had its own vCPU. PostgreSQL, Valkey, LocalStack and the JSON upstream ran in separate capped containers on the fourth vCPU. NeoCloud used two VMs per app with eight concurrent HTTP requests per VM. OpenResty used two workers with `multi_accept on` and 60-second DynamoDB connection reuse. [GitHub Actions job, attempt 1](https://github.com/flying-dice/neoc/actions/runs/47445501227/job/145433934444)

| Warm mixed load | Runtime | Valid requests/s | p95 | p99 |
| --- | --- | ---: | ---: | ---: |
| 400 offered requests/s | NeoCloud | 400.1 | 2.68 ms | 3.24 ms |
| 400 offered requests/s | OpenResty | 400.1 | 6.25 ms | 8.43 ms |
| 32 concurrent clients | NeoCloud | 1,772.7 | 81.01 ms | 96.62 ms |
| 32 concurrent clients | OpenResty | 1,814.4 | 45.43 ms | 64.09 ms |

Each row reports medians from three 12-second trials. All twelve trials recorded zero invalid responses and zero dropped arrivals. At the offered rate, NeoCloud had lower mixed p95 and p99. With 32 concurrent clients, OpenResty served about 2.4% more requests/s and had lower mixed p95 and p99. NeoCloud still had lower p95 in five of the six request cases in that test. DynamoDB had the longest tails in both stacks. This calibration used the hosted CPU profile and full CJSON on OpenResty. A dedicated calibration gives each backing service its own CPU. [All twelve raw trials and their provenance](https://github.com/flying-dice/neoc/blob/c24bd7504bf655a9b6cc06b10da642cb4447a0bd/crates/neocloud/benchmarks/openresty/reference-github-hosted.json)

## Source receipt

- The checked-out source and NeoCloud image use commit `e20cd7127b84d6709fedb5c5aca5463dc2be8023`. [Source](https://github.com/flying-dice/neoc/commit/e20cd7127b84d6709fedb5c5aca5463dc2be8023)
- GitHub Actions artifact `15901162144` from run `47445501227`, attempt `1`, has SHA-256 `8b78dad236140211dde0e984ea80e2054300acdee57aca8a7d514f023a129d54`. The downloaded ZIP matched this digest. [Original artifact](https://github.com/flying-dice/neoc/actions/runs/47445501227/artifacts/15901162144)
- The checked snapshot is the artifact's `baseline.json` with SHA-256 `fc84b2eb9691359757adbdbc2af572224e507cdc87d6df9cd6363e9459f4733b`. Its samples exactly match the twelve original k6 JSON files, and it passed a replay through the regression report. [Checked snapshot](https://github.com/flying-dice/neoc/blob/c24bd7504bf655a9b6cc06b10da642cb4447a0bd/crates/neocloud/benchmarks/openresty/reference-github-hosted.json)

### When one of ten apps gets busy

At 600 foreground requests/s, both runtimes served all foreground arrivals in the CPU and I/O runs. Eight clients added extra work to the tenth app. With CPU-heavy hashing, the other nine apps saw p99 of **22.49 ms on NeoCloud and 3.95 ms on OpenResty**. The tenth app finished 204 and 215 hashes/s respectively. With the 30 ms upstream delay, the two runtimes each completed about 262 extra calls/s, and the other nine apps saw p99 of 1.74 ms and 1.44 ms. OpenResty had dedicated app worker pools and `multi_accept on`. Each pair held both runtimes to two vCPUs and 2 GiB. GitHub assigned different CPU models to the CPU and I/O jobs, so compare the runtimes within each job. [CPU evidence](https://github.com/flying-dice/neoc/blob/5d6a439b1e7827682c6d538c0d14715648a5849d/crates/neocloud/benchmarks/openresty/neighbors/reference-github-hosted-cpu.source.json) · [I/O evidence](https://github.com/flying-dice/neoc/blob/5d6a439b1e7827682c6d538c0d14715648a5849d/crates/neocloud/benchmarks/openresty/neighbors/reference-github-hosted-io.source.json)
