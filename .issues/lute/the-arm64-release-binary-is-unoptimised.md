# The arm64 release binary is unoptimised

- **What:** Lute v1.0.0's release job for arm64 configures its build directory twice and loses `Release`, so the published arm64 binary (and `ghcr.io/luau-lang/lute:bin-1.0.0` on arm64) runs plain Luau 4-5x slower than v1.0.0 built as a release.
- **See it:** [the reference measurement](../../crates/neoc/benchmarks/lute/results/2026-12-06-lute-reference.md).
- **neoc:** benchmarks compare against Lute built from its tag as a release (`crates/neoc/benchmarks/lute/Dockerfile`); [decision 026](../../crates/neoc/requirements/decisions/026-lute-is-neocs-reference.md) names Lute as the reference. Tooling uses the published binary, where speed does not matter.
- **Found:** 2026-12-06.
