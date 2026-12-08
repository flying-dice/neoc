---
type: story
importance: "Must have"
---

# Develop, bench and release my native module at one NeoC version

As a core engineer who keeps a native module in its own repository (`flying-dice/neoc-vnd-<name>`), I want to test, bench, measure and release it with only what NeoC publishes, pinned to one NeoC version, so that the module, its kit and its CI cannot drift apart without a clear refusal.

## Acceptance criteria

- NeoC publishes the module kit image `ghcr.io/flying-dice/neoc-module-kit` for linux/amd64 and linux/arm64 with the same tags as `ghcr.io/flying-dice/neoc`: `edge` from `develop`, `<version>`, `<major>.<minor>` and `latest` from a tag. Its `neoc` is built from the commit the image is published from. A pull request builds it and smoke-tests it on both architectures without publishing.
- The kit's `spec` builds the module's release library, checks it with `neoc module check`, benches it against its OpenResty references, then runs the module's spec with `NEOC`, `SPEC_LIBRARY` and `SPEC_BENCH_REPORT`, and fails when the spec fails or the bench fails a gate. `bench`, `units`, `profile`, `build`, `doctor` and the passthrough commands behave as [tooling/module-kit/README.md](../../../../tooling/module-kit/README.md) describes.
- Every kit command starts by naming the image's version, its neoc's version and commit, the module ABI and the gungraun-runner version. `bench.json` records them under `kit`, and `bench.md` ends with them.
- The kit refuses, before building and with the fix in the message: a `neoc-module` locked to another NeoC release than a release kit's (by tag or commit); a `tag` pin under an edge kit; an `mlua` other than the ABI's; and, for `units`, a `gungraun` other than the kit's gungraun-runner. After a build it refuses a library that `neoc module check` rejects.
- `spec --coverage` runs the spec against a library whose crate is built with `-C instrument-coverage`. Each neoc process that loads it writes a profile, and the run fails under 100% of the lines of the module's `src/` (dependencies and `src/*_tests.rs` excluded), listing every line that did not run. `coverage-units` does the same for the module's Rust unit tests under `cargo llvm-cov --no-default-features --lib`. Both report regions without gating them.
- The reusable workflow `native-module-ci.yml`, called with `neoc: <version|edge>`, runs `spec`, `spec --coverage --no-bench`, `units` and `coverage-units` in the kit image on Linux x86-64 and arm64, puts bench.md and both coverage reports in the job summary, and uploads `bench/out`. On macOS arm64 it runs the spec with the release binary of that version. For `edge` the macOS jobs are skipped with a notice.
- The reusable workflow `native-module-release.yml` builds, checks, packages and verifies `neoc-<name>-<version>-<target>.tar.gz` (library, `types/<name>.d.luau`, `manifest.json` with name, version, target, ABI and neoc version) with a `.sha256` for the three supported targets (`x86_64-unknown-linux-gnu`, `aarch64-unknown-linux-gnu` and `aarch64-apple-darwin`; no Intel Macs, [decision 039](../decisions/039-intel-macs-are-not-supported.md)). On a tag `v<version>` it attaches them to the calling repository's release. It refuses `edge`.
- Both workflows refuse to run at a ref other than `v<neoc>` (or `develop` for edge) when the run's referenced workflows are readable (`actions: read`), and they run `neoc-kit doctor` against the module's Cargo.lock before building.

**Status today:** criteria 2 to 5 were met locally on arm64 (Docker Desktop) with the kit built from this commit, against `neoc-vnd-simd-json` and the kit's example module, and the image smoke test passed. Criterion 1 is met when the Images workflow on develop publishes to the GitHub Container Registry, which needs no secrets. Criteria 6 to 8 are checked by actionlint only: they run in a module repository, and their macOS and release paths need a NeoC release whose binaries carry the current ABI.

## Related

- Story: [Test my native module with a released neoc](028-test-a-native-module-with-a-released-neoc.md)
- Design: [Distribute vendored modules as native plugins](../designs/007-vendored-native-plugins.md#module-repository-workflow)
