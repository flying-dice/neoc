---
type: story
importance: "Must have"
---

# Use the built-in modules for common needs

> **Changing 2026-12-06:** built-in modules move from the `std:` and `lib:` names to `@neoc/<name>` ([decision 029](../decisions/029-neocs-own-library-lives-under-neoc-and-stays-reference-first.md)). The criteria below describe what ships today.

As a product engineer or home-lab user, I want a curated library of modules ready to require, so that my Luau is the business logic and each small idea needs no dependency of its own.

## Acceptance criteria

- Built-in modules are required by name in two namespaces: `std:` (for example `std:fs`) and `lib:` (for example `lib:http`, `lib:json`, `lib:unicode`, `lib:test`); the [catalogue](../designs/006-built-in-module-catalogue.md) lists all 44.
- A built-in module is an entry of `package.preload`, so it follows the same loading and permission rules as any other module.
- Every module of the catalogue is present in the released binary.
- A built-in module needs nothing installed on the machine beyond neoc (a module that talks to a service, such as `lib:http` to a server, needs that service).
- A built-in module that does not exist is an error that lists the closest names.

**Status today:** met 1, 2, 3, 4, 5. The namespaces mean: `std:` mirrors the Rust standard library, `lib:` fills gaps and holds neoc's own modules. A crate neoc does not carry is a native module in its own repository, distributed separately ([design 007](../designs/007-vendored-native-plugins.md)); the sixteen former `vnd:` modules left neoc this way on 2026-12-06.

## Notes

A module joins the catalogue by being added to neoc's own source and shipped in a release; anything else is a [native module](010-use-a-native-module.md), built on `neoc-module` and the module kit in a repository of its own (start from [neoc-module-template](https://github.com/flying-dice/neoc-module-template); [neoc-vnd-simd-json](https://github.com/flying-dice/neoc-vnd-simd-json) is the reference).

## Related

- Design: [Built-in module catalogue and the script environment](../designs/006-built-in-module-catalogue.md)
- Design: [Native module contract](../designs/004-native-module-contract.md)
- Design: [Native modules live in their own repositories](../designs/007-vendored-native-plugins.md)

## Module performance verification

Reject a trial when its process fails or emits a Rust panic on standard error, even if it reports a valid timing and exits successfully. Keep standard error diagnostics visible when reporting the result.

Measure a module through its public Luau API with a reproducible input and checked output. Compare optimized builds on the same host with tracing off. Include a second workload that exercises a different path. Preserve grants, return values, errors and limits. For workloads that open OS resources, allow a recorded per-sample operation limit shared by both builds and the control. Record raw paired timings and the decision for each module so another worker can repeat the comparison. The [module tuning skill](../../../../.agents/skills/tune-neoc-module/SKILL.md) defines the workflow.

When a fixture starts a service or a child process that lasts across operations, it can return cleanup to run outside the timed interval. Run cleanup after discovery and after each trial, including when a workload fails. Preserve the workload failure if cleanup also fails. Fixtures without cleanup keep their existing drivers.

## Cross-runtime regression baseline

For each public module and product feature, identify the workload, its checked result and its reference in the performance matrix. Exercise equivalent operations with optimized neoc and OpenResty on the same runner. Keep explicit coverage gaps and product-specific features visible. Never use an unrelated operation as a substitute.

A GitHub run must preserve its source revision, runner profile, input and implementation identities, trial order, raw times and validation outcome. Collect calibration evidence separately from comparison against an accepted baseline. Missing cases, changed workloads, failed results and incompatible runner profiles must be visible before performance is graded. Track absolute neoc cost and the paired OpenResty ratio so a slowdown shared by both can be seen.

## OpenResty comparator selection

Use the public OpenResty, NGINX or bundled LuaJIT API when it provides the required operation. Otherwise research a published OpenResty-compatible module, cite its upstream API, and exercise that module through its supported interface. Identify external backends, mocks, configuration and missing semantics. A hand-written substitute or an untested module cannot establish comparable performance.

Assess feature coverage separately from timing. Record the exact matched operation, remaining differences, measurement provenance and the direction of the performance ratio. Mark changed or unmeasured comparators pending until a correctness-checked paired run measures them.
