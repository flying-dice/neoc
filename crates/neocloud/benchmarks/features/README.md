# neoc and NeoCloud feature benchmarks

The feature inventory follows the standalone [neoc requirements](../../../neoc/requirements/index.md) and the hosting [NeoCloud requirements](../../requirements/index.md). The coverage check collects their [black-box acceptance suite](../../../../spec/README.md) and resolves each pytest story marker, and each scenario tag of the [Gherkin features](../../features/README.md) (the console's in [console/features](../../console/features)) (`@ac-<n>` under the feature's `@story-<id>`), to the acceptance criterion it exercises. It checks the inventory against the NeoCloud platform module catalog and verifies each module's named spec. The inventory includes the scope of every OpenResty pair and the reason for each criterion that lacks a collected test. [Feature inventory](features.json)

## Validate coverage

The CI lint job validates the inventory and uploads `feature-inventory`. Its `coverage.csv` links each separately exercised criterion to the repository check, or to the story that explicitly defers it. Both numbered and bulleted acceptance lists use the order in the requirements document.

```sh
python3 -m venv spec/.venv
spec/.venv/bin/pip install -r spec/requirements.txt
PATH="$PWD/spec/.venv/bin:$PATH" scripts/lute.sh run crates/neocloud/benchmarks/features/bench.luau validate --out .tmp/feature-inventory
```

The runner is Luau on the pinned Lute (`scripts/lute.sh`). Each lane runs under the Luau spec runner (`spec/run.luau`, with `--receipts`); [spec-items.luau](spec-items.luau) lists the tests and the criteria they encode for `validate` (it runs from a temporary copy of `spec/`, so nothing in the checkout is written). Only the console's Playwright lane, `neocloud-ui`, is still pytest: it needs `python3` with the spec environment's `bin` first on the `PATH`, and the `feature_receipts.py` plugin.

Open `coverage.csv` from the `performance-inventory-<attempt>` artifact for one row per acceptance criterion. Each row names its collected tests, matching OpenResty workload IDs and known coverage limits. Execution results are in the measurement artifacts. The output also includes the requirement text, acceptance status in the vault, the collected parametrized tests, comparison scope and documented coverage gaps. Validation exits nonzero on a stale story classification, uncovered criterion without a gap entry, gap entry with a new test, missing platform module, invalid named spec or missing comparison fixture.

## Time a feature suite

Use the acceptance suite's existing local or Docker target. Prepare local binaries or images before benchmarking and record the runner label, CPU allocation and dependency versions when calibrating. UI runs use Chromium. Valkey and Kafka cases require their corresponding `NEOCLOUD_SPEC_*` services, as described in the spec setup. [Acceptance suite setup](../../../../spec/README.md)

```sh
export PATH="$PWD/spec/.venv/bin:$PATH"
feature_runner=crates/neocloud/benchmarks/features/bench.luau
scripts/lute.sh run "$feature_runner" run --suite neoc --out .tmp/neoc-control \
  --rounds 3 --runner my-linux-worker -- --target docker
scripts/lute.sh run "$feature_runner" run --suite neocloud-api --out .tmp/cloud-api --rounds 1 \
  -- --target docker
scripts/lute.sh run "$feature_runner" run --suite neocloud-ui --out .tmp/cloud-ui --rounds 1 \
  -- --target docker
```

Pass `--target docker` or filter texts (a spec test whose `file::name` contains one) after `--` to repeat a smaller group of checks (`neocloud-ui` takes pytest arguments). A round uses a fresh spec-runner process with the same ordered test selection. Fixtures use their normal scopes within each round. The suite records a separate duration in nanoseconds for setup, call and teardown. The timing metric is the median call phase for each passing pytest node ID, including assertions and any wait explicitly in the test body. Fixture provisioning and session cleanup are visible in the raw phase receipts. These end-to-end timings describe the full acceptance operation for the selected target, including Docker transport when used.

For a NeoCloud API calibration with the supported cache and queue adapters, run the Docker target through the service wrapper. It starts disposable Valkey and Kafka-compatible containers, exports endpoints for the specs and removes the containers after the run.

```sh
bash crates/neocloud/benchmarks/features/with-api-adapters.sh \
  scripts/lute.sh run "$feature_runner" run --suite neocloud-api \
  --out .tmp/cloud-api-with-adapters --rounds 3 --runner my-linux-worker -- --target docker
```

The `neocloud-embedded` suite runs on a non-root Linux account and measures the built executable directly. It covers one-node startup, restart and signals, local dev file watching, auto-generated keys and loopback operation. The image wrapper records the image ID and binary SHA-256. Each round starts with a private home and an empty PostgreSQL distribution cache. The cold-install check runs first. The remaining startup checks reuse the installed distribution. The initial download requires network access.

```sh
bash crates/neocloud/benchmarks/features/with-embedded-binary.sh neocloud:matrix \
  scripts/lute.sh run "$feature_runner" run --suite neocloud-embedded \
  --out .tmp/cloud-embedded --rounds 3 --runner my-linux-worker -- --target local
```

For an existing Linux binary, set `NEOCLOUD_BIN` and pass the same suite and target. Set `NEOCLOUD_SPEC_COLD_EMBEDDED=1` to include a cold download in the measured selection.

Each output directory contains `inventory.json`, the full collection selection and log, run provenance and individual `round-*/ids.txt`, `round-*/receipts.json` (merged from `receipts-<n>.json`, one per runner invocation) and `round-*/spec.log` files (the pytest lane: `selection.json`, `receipts.jsonl`, `pytest.log`). A receipt identifies the test (`<suite>/<file>::<name>`), its outcome and its seconds. `baseline.json` records the selected criterion map, `PASSED`, `SKIPPED`, and `XFAIL` outcomes, and median timing for each passing check. `gate.json` records run validity and any regression failures.

## Grade a feature baseline

```sh
scripts/lute.sh run "$feature_runner" run --suite neoc --out .tmp/neoc-candidate \
  --rounds 3 --runner my-linux-worker --baseline .tmp/neoc-control/baseline.json \
  --tolerance 0.15 --noise-floor-ms 5 -- --target docker
```

Calibration and grading require the same runner, suite, target, Python version, optional dependency availability and at least three rounds. Grading compares the tests both runs have: a test only the candidate has is reported as `new, untimed` (no reference yet) and one only the reference has as `retired`, both listed in `gate.json` and the log, and neither fails the run, so adding, removing or migrating tests does not stop the comparison of the unchanged ones. A run that shares no test with the baseline compared nothing: it fails as `not comparable` instead of passing. A missing receipt, changed requirement mapping, changed outcome, test failure or strict XPASS fails the run. A regression is a passing test's median call duration above the baseline plus its relative tolerance and the additive noise floor. Review skipped and expected-failure outcomes in the calibration artifact before adopting it. The criteria marked as coverage gaps remain visible in the inventory.

## Performance criteria against the OpenResty reference

Decided by the product owner on 6 December 2026: [Grade performance against the pinned OpenResty reference](../../requirements/decisions/039-grade-performance-against-the-openresty-reference.md). Story 021's KV criterion (1.61x on get today) is a known failing criterion.

Stories stay generic; where a story's acceptance criterion asks for performance it is relative to the pinned OpenResty reference: within 1.5x of the reference, and above 1.1x it warns. The paired lanes grade it. For each paired workload the ratio is the neoc (or NeoCloud) time divided by the reference time from the same paired run: the median of the per-trial ratios for the CLI and module lanes, the median over rounds for each platform metric. Every paired workload gets its ratio computed and labelled (`pass`, `warn` above 1.1, `over 1.5x`, or `not comparable`), with a `::warning` annotation in GitHub Actions for anything over 1.1. The gate applies where a criterion asks for it: only a workload that a `paired-reference-lane` entry in `features.json` ties to a comparison (today `platform-kv`, and `cli-require` and `cli-args` once their criteria land) can fail the lane, above 1.5x or with no reference time to grade. That set is derived from the inventory, not listed again. The rest, including every module workload, is reported until the internal-module rollout adds criteria for it. The platform cron metric has no like-for-like reference (the scheduler wake is aligned differently by design) and is always `not comparable`. The bounds are the constants `MAX_RATIO` and `WARN_RATIO` in [ratio_gate.luau](../../../neoc/benchmarks/openresty/ratio_gate.luau), the module kit's `max_ratio` and `warn_ratio` semantics (the bound itself passes); a comparison may only tighten them, and a looser value is refused. `grade_libraries.luau` (CLI and module lanes), `platform/grade_hosted.luau` and `bench.luau compare` apply them through `ratio_lanes.luau` and record the labels under `ratio` in `gate.json` (hosted) or `ratio.json` (compare). This is separate from the self-baseline comparisons above, which only report change against an accepted calibration of each runtime. Per-test pytest wall times are not performance criteria.

## Compare matched operations

Run standalone Lua CLI cases with `compare --case cli-inline`, `cli-args` or `cli-require`. Supply local executables with `--neoc-bin` and `--resty-bin`. Each pair sets up identical inputs, validates stdout and exit status in a preflight, then alternates runtime order for `--rounds` paired trials. The metric includes the elapsed time to start both the launcher and engine, execute a small program and return its result. The output retains versions, raw trial receipts and medians.

```sh
scripts/lute.sh run "$feature_runner" compare --case cli-require --out .tmp/cli-require \
  --neoc-bin target/release/neoc --resty-bin /usr/local/openresty/bin/resty --rounds 10
```

Use `compare --case http`, `json`, `projection`, `postgres`, `redis` or `dynamo` to run one named workload with the existing four-app service harness. Use `compare --case neighbors` for the ten-app interference profile. The service benchmark metrics come from requests to warmed, preflighted containers. The output retains the original per-trial k6 samples, reports and provenance under `samples/`, along with the feature scope and benchmark log. Settings, CPU allocation and service calibration are documented in the [four-app benchmark](../openresty/README.md) and [ten-app benchmark](../openresty/neighbors/README.md).

```sh
BENCH_SKIP_BUILD=1 BENCH_NEO_IMAGE=neocloud:openresty-bench \
  scripts/lute.sh run "$feature_runner" compare --case postgres --out .tmp/postgres
NEIGHBOR_NOISE_OPERATION=io BENCH_SKIP_BUILD=1 BENCH_NEO_IMAGE=neocloud:neighbors-bench \
  scripts/lute.sh run "$feature_runner" compare --case neighbors --out .tmp/neighbors-io
```

The projection workload defaults to a selective pair. For a full-document pair set `BENCH_NEO_JSON_MODE=full BENCH_OPENRESTY_JSON_MODE=full` and use a separate output directory. OpenResty defaults to the published `lua-rapidjson` DOM and JSON Pointer API and uses bundled CJSON in full mode. The story and platform-module specs cover broader contracts such as role isolation, durable state, revocable grants and adapter switching.

## Run the containerized CLI and platform gates

The Linux CLI wrapper runs both launchers inside the module job's OpenResty image. It stages the neoc image's binary before the timed interval and retains a shared reference across the three cold-start cases. The runner (`cli_cases.luau`) is Luau: the wrapper mounts the host's pinned Lute (`scripts/lute.sh --path`, so the host and the image share an architecture) and runs it as the container's entry point. The platform lane's measuring client, `platform/measure.py`, stays Python: it runs in the compose `measure` service's image, which has Python and no Lute, and the platform grading (`platform/measure.luau`, `platform/grade_hosted.luau`) is the Luau twin of its `valid_report` and `grade`.

```sh
bash crates/neocloud/benchmarks/features/cli-in-container.sh openresty:matrix \
  --neoc-image neoc:matrix --runner linux-model --out .tmp/cli-control
bash crates/neocloud/benchmarks/features/cli-in-container.sh openresty:matrix \
  --neoc-image neoc:matrix --runner linux-model --out .tmp/cli-candidate \
  --baseline .tmp/cli-control/baseline.json
```

The additional platform cases use warmed NeoCloud and OpenResty workers and one independently capped PostgreSQL service. Select an individual case with `compare --case platform-env`, `platform-node`, `platform-kv`, `platform-queue` or `platform-cron`. The complete lane runs all five.

```sh
FEATURE_NEO_IMAGE=neocloud:matrix FEATURE_RESTY_IMAGE=openresty:matrix \
  FEATURE_SAMPLES=.tmp/platform-control \
  bash crates/neocloud/benchmarks/features/platform/run.sh --runner linux-model --rounds 3
FEATURE_NEO_IMAGE=neocloud:matrix FEATURE_RESTY_IMAGE=openresty:matrix \
  FEATURE_SAMPLES=.tmp/platform-candidate \
  bash crates/neocloud/benchmarks/features/platform/run.sh --runner linux-model --rounds 3 \
  --baseline .tmp/platform-control/baseline.json
```

`platform-kv` grades the matched scalar write and read independently. `platform-queue` grades submission and elapsed time until the client observes the committed consumer result. Both idle queue consumers poll every half second. The OpenResty worker calls `pgmq.send`, `pgmq.read` and `pgmq.delete` through pgmoon. The runner downloads the pinned, checksum-verified PGMQ SQL and installs it in the same PostgreSQL 17 service during database initialization. Preflight verifies the submitted ID and observes the matching committed result. The result INSERT and acknowledgement share one statement. Delay and retries require their own workloads. Samples from the former handwritten queue control do not measure PGMQ. The platform gate requires a fresh calibration for the changed fixtures. [PGMQ SQL API](https://pgmq.github.io/pgmq/api/sql/functions/) · [Source lock](platform/pgmq.lock)

`platform-cron` grades the interval from a shared UTC deadline to the PostgreSQL timestamp taken during the callback’s INSERT. The committed row is read afterward. The metric includes the scheduler wake phase. After preflight, each trial repeats environment and node reads 11 times, KV writes and reads seven times, and queue submission and delivery three times. The gate uses trial medians and retains the individual operation times. The cron workload observes one scheduled callback per trial. A three-round calibration plus preflight spans four minute boundaries.

The gate also checks OpenResty control drift. Queue delivery and cron allow wider timing floors to account for their polling and timer policies. Baselines require an exact match in cases, paired trials, worker assignment, client CPU affinity, runner, OpenResty version and fixture identity.

On GitHub, a changed CPU model or drift in the historical OpenResty control triggers a same-job replay of the accepted NeoCloud revision, using the same workloads, allocation, OpenResty and PostgreSQL images. The artifact retains the historical comparison, candidate and replay trials, and `platform/comparison.json`. If OpenResty still drifts on the same runner, the check is inconclusive.
