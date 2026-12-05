# First same-runner checks

These GitHub Actions jobs measured candidate revision `e13c10c95daeb8a48b7867c4697827a22d16d0dc` and replayed each accepted revision on the candidate's runner. Each gate file preserves the job's original verdict and historical comparison. The receipt records the job, artifact ID and GitHub digest, source revisions, and SHA-256 for every archived candidate and replay file. [Source receipt](same-runner-checks-20261205.source.json) · [Raw measurements](same-runner-checks-20261205.tar.gz)

| Lane | Verdict | What the same-runner check found |
| --- | --- | --- |
| Platform | Pass | All 15 pairs per revision passed across five operations. The OpenResty control and NeoCloud stayed within tolerance. [Gate](platform.gate.json) · [Actions job](https://github.com/flying-dice/neoc/actions/runs/47450837330/job/145452220641) |
| Libraries and cold CLI | Inconclusive | All 630 module and 30 CLI pairs per revision were valid. The sole alarm was a 20.1% increase in OpenResty's ASCII character diff time. [Gate](libraries.gate.json) · [Actions job](https://github.com/flying-dice/neoc/actions/runs/47450837330/job/145452220733) |
| CPU neighbors | Inconclusive | OpenResty exceeded tolerance in three per-app tail measurements. Clean tenant01 p99 moved from 1.291 to 2.143 ms. Both revisions completed 12 trials with zero invalid responses and drops. [Gate](neighbors-cpu.gate.json) · [Actions job](https://github.com/flying-dice/neoc/actions/runs/47450837437/job/145452056556) |
| I/O neighbors | Inconclusive | OpenResty exceeded tolerance in three per-app p99 measurements. Clean tenant04 moved from 0.927 to 1.392 ms. Both revisions completed 12 trials with zero invalid responses and drops. [Gate](neighbors-io.gate.json) · [Actions job](https://github.com/flying-dice/neoc/actions/runs/47450837437/job/145452056800) |

The neighbor gates retain the three NeoCloud p99 alarms in each profile. The drifting control prevents attributing those changes to NeoCloud. All four jobs completed measurement, replay and grading.

The later platform cron check records a threshold crossing on a compatible historical runner profile. [Cron evidence](platform-cron-20261205.md)

The native scaffold check also caught a Cargo build-time increase from 7.08 to 8.99 seconds across two different AMD CPU models. All four host checks passed their functional assertions. The source receipt and three candidate calls are retained for investigation. [Native build alert](native-build-timing.json)

The original worker-isolation check failed once in each of three full API rounds. A probe that observes an app log emitted after SQL returns passed three times on GitHub x86-64. It times the neighbour's ability to respond while the busy request still holds its slot. [Failed rounds and independent probe](api-worker-isolation.json)


## Native API and module audit

The [comparison journal](../../../../../../_docs/performance/log/2026-12-04-openresty-feature-and-cost-parity.md) records the outcomes of the strict JSON, PGMQ and bundled SHA-256 repeats. The archive includes the failed cross-CPU image reuse and the subsequent successful execution of all library workloads on Intel and AMD. The source receipt links each job and records GitHub's artifact digest and every retained file's checksum. [Source receipt](openresty-parity-repeat.source.json) · [Raw comparisons and verdicts](openresty-parity-repeat.tar.gz)
