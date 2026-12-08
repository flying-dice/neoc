---
name: tune-neoc-module
description: Profile and tune an assigned neoc module through its Luau API. Use for module performance work, before/after evidence, or a cloud-worker tuning assignment.
---

# Tune a neoc module

One worker owns one namespaced module on an isolated branch. The dispatcher assigns the module and starting SHA. In a fresh checkout, switch to the assigned SHA. This skill tunes the modules built into neoc (`std:` and `lib:`); a native module, which lives in its own repository, is tuned with the module kit instead (see the [neoc-module-dev skill](https://github.com/flying-dice/neoc-module-dev-skill)). List the in-tree modules with `scripts/lute.sh run crates/neoc/benchmarks/modules/run.luau list --pending`. Archive one result directory per assignment so workers can merge independently.

## Prepare a measurable case

1. Read the neoc requirements index, story 018, the module’s entry in design 006, its Rust implementation and its Luau contract tests. Name the operation, input size and unit of work. Identify its limits, errors and observable side effects.
2. Add `crates/neoc/benchmarks/modules/cases/<namespace>-<name>.luau`. Follow an existing case file. Return at least two ordered triples of a name, a callable and its exact expected result. The first is the target. The others guard a different path, such as dense input, a cache miss, Unicode composition or mutation. Construct input outside the callable. For changing results return a checked invariant. Assert relevant error and edge cases during setup. Use deterministic local services for I/O and validate the same responses on both sides.
   If a fixture holds a process or connection across operations, put `-- benchmark-cleanup` on its first line and return a cleanup function as the second value. The driver calls cleanup after discovery or measurement, outside timing, including after a failed workload.
3. Commit the fixtures locally while the module still has its original implementation. Use an empty directory **outside the checkout** for binaries and reports. Build both versions on the same worker with the same toolchain, flags and resource limits. The runner requires clean commits and verifies binary digests. A fresh cloud checkout needs the project Rust toolchain, Cargo dependencies, git and network access to fetch the pinned Lute (`scripts/lute.sh`).

## Measure, diagnose, change

From the repository root, substitute the assigned module and use the same shell for the commands below.

```sh
r=crates/neoc/benchmarks/modules/run.luau
module=@neoc/hex
work=$(mktemp -d)
scripts/lute.sh run "$r" build "$work/base"
scripts/lute.sh run "$r" compare --module "$module" --baseline "$work/base" --candidate "$work/base" --out "$work/control.json"
```

The control runs the same binary on both sides. Every workload must stay within 5% median paired difference. A noisy control exits nonzero. Remove competing work or move to an isolated runner, preserve the failed report, and start a new control file. Run measured workloads sequentially. Only parallelize jobs across independent CPU allocations.

Profile the baseline target separately. Set iterations to roughly one second of work using the control’s iteration count and elapsed nanoseconds. `profile` accepts a one-based `--case`. It uses the repository’s Samply wrapper. Open the saved CPU profile with `samply load`. For time spent waiting use the shared CLI trace capture and inspect active versus wall time. On a worker without perf access, use that trace or an isolated diagnostic counter to establish the cost. Record the limitation. [Profiling tools](../../../crates/neocloud/benchmarks/diagnostics/README.md)

```sh
scripts/lute.sh run "$r" profile "$work/base" "$module" "$work/cpu" --iterations 30000
```

Record a specific observation, its suspected cause and one candidate change. Preserve public API, resource caps, errors and cancellation. Add the regression check first if the change introduces a new failure mode. Commit the candidate locally. Then run:

```sh
scripts/lute.sh run "$r" build "$work/candidate"
scripts/lute.sh run "$r" compare --module "$module" --baseline "$work/base" --candidate "$work/candidate" \
  --control "$work/control.json" --out "$work/comparison.json"
```

For workloads opening fresh sockets or processes, set `--max-iterations N` on the control and comparison if calibration would exhaust host resources. For variable operations such as process or container startup, set `--sample-ms` to average multiple operations per sample. Use matching settings for control and comparison. Record the bound and use an appropriately bounded profile.

Both binaries receive the same fixture, operation count and grants. Add `--grant <module>` to both comparisons and profiling if the fixture needs an additional dependency. Setup, CLI startup and warmup are outside the timed interval. Seven pairs alternate order. The runner disables CLI tracing during scoring.

## Make and publish the decision

- **Keep** requires a target median paired reduction of at least 5%, a faster candidate in at least six of seven pairs, and no guard median over 5% slower. Run the owning crate tests and Clippy, the cross-module Luau suite and the repository gate from AGENTS.md. Review permissions and the generated API if the binding implementation changed.
- **Review** means retain the evidence and revise or drop the candidate. Reuse exactly the same baseline, workloads and control for a revision. Keep all scored attempts. If the fixture changes, redo the baseline control. A completed investigation may conclude that the original implementation should remain.
- Store `control.json`, the final `comparison.json` and a short explanation under `crates/neoc/benchmarks/modules/results/<module>-<run>/`. Include both build SHAs, input sizes, profile observation, tests, and any blocked checks. Attach native profiles separately when available. The runner’s inventory marks a module measured when its comparison is archived. Repeat periodically when the workload or implementation changes.
- For service throughput or tail-latency claims, run the uninstrumented NeoCloud service benchmark with both workers at 2 vCPU and 2 GiB. The module runner measures warm binding calls on the recorded host.

**Dispatch example**

> Use $tune-neoc-module on @neoc/base64 from the supplied base SHA. Profile the existing implementation, run the identical-binary control and the paired comparison, and return the decision, tests and raw evidence on your assigned branch.
