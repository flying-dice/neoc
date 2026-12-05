# Ten-app tails crossed the threshold while four-app service checks passed

In the ten-app CPU profile, six apps exceeded their clean-traffic p99 thresholds. With eight extra clients hashing on the tenth app, tenant02 also exceeded its p95 threshold. Its median across three trials rose from 14.474 to 16.951 ms. The fixed-seed mix offered 600 foreground requests per second. All twelve trials recorded zero invalid foreground responses and zero dropped arrivals. The calibration and check used Intel Xeon 6975P-C runners. Each runtime had two vCPUs and 2 GiB. These were separate GitHub machines with the same CPU model. The OpenResty control stayed within tolerance, and the gate recorded a regression. [Ten-app CPU check](https://github.com/flying-dice/neoc/actions/runs/47459808862/job/145482473689)

The table preserves the three source measurements in milliseconds for every NeoCloud alert. The last column gives tuned OpenResty's median for the same app and percentile in each run.

| Profile, app, percentile | Accepted NeoCloud trials | Candidate NeoCloud trials | OpenResty accepted → candidate |
| --- | --- | --- | --- |
| clean, tenant01, p(99) | 1.409, 2.145, 1.267 | 1.878, 2.091, 0.919 | 1.195 → 1.273 |
| clean, tenant04, p(99) | 1.762, 0.858, 0.658 | 1.383, 0.818, 1.504 | 0.917 → 1.143 |
| clean, tenant06, p(99) | 2.794, 0.861, 0.704 | 1.672, 0.543, 1.478 | 1.289 → 1.203 |
| clean, tenant08, p(99) | 2.546, 1.249, 0.524 | 2.247, 1.842, 0.672 | 1.572 → 1.098 |
| clean, tenant09, p(99) | 1.412, 0.900, 0.721 | 2.028, 1.419, 1.234 | 0.932 → 0.975 |
| clean, tenant10, p(99) | 1.688, 0.424, 0.642 | 2.145, 0.850, 1.166 | 1.383 → 1.356 |
| noisy, tenant02, p(95) | 14.474, 13.513, 16.697 | 17.152, 15.606, 16.951 | 2.996 → 3.007 |

The four-app service gate for the same revision passed after replaying its accepted revision on the candidate machine. The I/O-heavy ten-app check was inconclusive because the OpenResty control moved. A single mixed-service p99 therefore misses changes visible to an individual tenant. [Four-app check](https://github.com/flying-dice/neoc/actions/runs/47459808910) · [Ten-app I/O check](https://github.com/flying-dice/neoc/actions/runs/47459808862)

The candidate was `146f19c59c784da329df219c8db9fd95c56c125f`. Artifact `15905824053` had digest `sha256:a59f4c247b9108c4ceded995b12771ab24f704c2f509605a989e98a220367446` on download, and its snapshot matched all twelve raw trial files. [Candidate artifact](https://github.com/flying-dice/neoc/actions/runs/47459808862/artifacts/15905824053) · [Accepted raw trials](https://github.com/flying-dice/neoc/blob/5d6a439b1e7827682c6d538c0d14715648a5849d/crates/neocloud/benchmarks/openresty/neighbors/reference-github-hosted-cpu.json)

The separate feature repeat kept all 365 passing NeoCloud API checks and the same 18 skipped cases. Seven passing scenarios crossed their timing thresholds. One was a rollback held for a revoked module, which moved from 216 to 423 ms. The browser, platform API pairs, Rust embedding, direct-host CLI, and bundled offline checks passed. The standalone Docker and embedded-database feature suites also flagged timing changes. The library replay recorded OpenResty control drift. The original calibrations remain the comparison point. [Complete feature and library check](https://github.com/flying-dice/neoc/actions/runs/47459808864) · [API timings](https://github.com/flying-dice/neoc/actions/runs/47459808864/job/145482523893)
