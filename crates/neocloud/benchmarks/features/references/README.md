# Reading the GitHub baseline

The library matrix covers 65 workloads from 44 registered neoc libraries. The OpenResty audit qualified 61 paired workloads and records neoc-only timings for the other four. The CSV publishes performance verdicts only for verified operations with a matching calibration. At that calibration, 389 of the 407 acceptance criteria across 66 neoc and NeoCloud stories had at least one passing GitHub timing; the other 18 are documented coverage gaps with no collected test. Of 798 collected test IDs, 793 have a passing timing in at least one configuration. The matrix lists the other five by name, including the skipped cron recovery scenarios and expected-failing interrupt case. [Library matrix](libraries.csv) · [Feature coverage](coverage.csv) · [Full API calibration](https://github.com/flying-dice/neoc/actions/runs/47607050946/job/145948019864)

A reference is the result of a successful calibration job. Each `<lane>.source.json` identifies the exact commit, run, attempt, job and artifact. It records SHA-256 digests for the GitHub artifact and the copy kept here, along with the runner’s CPU model and kernel. For a product-only timing alert, compare the hardware in the check and calibration before attributing a change to the application. Git history retains earlier calibrations when the workloads change.

| Lane | Unit of work | Evidence to inspect |
| --- | --- | --- |
| `modules` | A warm public library operation, run in both VMs when a verified counterpart exists | The snapshot contains all paired repetitions, their order, iteration counts, fixture hashes and runtime metadata. Divide each runtime’s elapsed nanoseconds by its iteration count. |
| `cli` | Launch, execute a checked Lua program and exit | The snapshot gives medians and paired timings. The compressed receipts include commands, exit status, output and elapsed time for each invocation. |
| `platform` | A hosted call such as a durable write, queue delivery or scheduled callback | Inspect each operation and both runtimes. Queue submission and observed delivery have separate timings. |
| `neoc-host` | Exercise terminal redirection and scaffold/build a native Rust library on the host | The released Linux configuration runs with independent terminal and file descriptors and the pinned host toolchain. |
| `embedding` | Invoke an optimized Rust fixture for a public embedding contract | Eight acceptance checks cover host-selected modules, policy, sources, native loaders and worker inheritance. |
| `neoc`, `neocloud-api`, `neocloud-ui` | A named acceptance test on the Docker target | The snapshot maps each test to its requirement, outcome and median call time. Compressed receipts preserve setup, call and teardown for every round. Only passing tests have a timing reference. |

The compressed files contain a JSON object keyed by the path of each raw receipt in the GitHub artifact. For example, `gzip -dc neoc.raw.json.gz | jq -r '."neoc/round-01/receipts.jsonl"'` prints the first standalone feature round. Warm library timings and cold command times measure different work.

The published matrix lists the passing tests with accepted timings, the matching OpenResty workloads and any known limits for each acceptance criterion. The inventory job rebuilds it on every benchmarked change. [Feature coverage matrix](coverage.csv) · [Library timings and comparator notes](libraries.csv)

Use the service harness for offered-load, saturation and tail-latency measurements. [Comparison definitions](../features.json) · [Four-app service benchmark](../../openresty/README.md) · [Ten-app benchmark](../../openresty/neighbors/README.md) · [Calibration and promotion procedure](../../../../../.agents/skills/performance-baseline/SKILL.md)

The `neocloud-embedded` suite uses the optimized Linux executable with its own PostgreSQL installation. The `neocloud-offline` suite starts its bundled distribution in a container with only loopback networking. Both record startup and clean shutdown. The embedded installation also checks whether a second node can reuse its cached distribution.

## Pending recalibration

- `cli` `cli-error`: neoc now names a failing chunk by its file, so the case requires `failure.lua:2: parity-sentinel` on neoc's stderr (`cli_cases.py`) where the accepted calibration's raw trials hold `[string "failure.lua"]:2:`. The kept `cli.json` and `cli.source.json` stay as that GitHub artifact recorded them, so the case's fixture differs from the reference until the lane is recalibrated and promoted with the [performance-baseline procedure](../../../../../.agents/skills/performance-baseline/SKILL.md). Do not edit the reference by hand.
