# spec: the requirements vaults as an executable acceptance suite

Black-box pytest suites that drive the built `neoc` binary (and, in `spec/neocloud/`, a NeoCloud node) and encode the
acceptance criteria of the vaults in `crates/<project>/requirements/`. Expectations come from the vault, never from the code.

## Setup and run

```sh
python3 -m venv spec/.venv && spec/.venv/bin/pip install -r spec/requirements.txt   # Python 3.9+
spec/.venv/bin/pytest spec/neoc -q                  # builds target/debug/neoc once (cargo build -p neoc)
spec/.venv/bin/pytest spec/neoc -q --spec-report    # story / criterion -> tests -> PASS FAIL XFAIL SKIP table
spec/.venv/bin/pytest spec/neoc/test_007_run_a_package.py -q     # one story
```

- `NEOC_BIN=/path/to/neoc` tests an existing binary instead of building one.
- `SPEC_SKIP_CARGO=1` skips the one test that runs `cargo build --release` on a scaffolded crate.
- Native-module tests build `crates/neoc-module/tests/fixture` with cargo into a temp target dir (once per session) and a
  few tiny C libraries with `cc`; they skip off Linux/macOS or without a C compiler. The examples tests
  (`neoc/test_examples.py`, `neocloud/test_examples.py`) build the two Rust examples in `examples/` the same way, with
  `cargo build --release`; the first build fetches their crates (`xxhash-rust`, `sha2`) unless cargo has them cached.
  `SPEC_SKIP_CARGO=1` skips those too.
- Tests run in temp dirs with their own `HOME` and a scrubbed environment; nothing outside `spec/` is touched
  (`spec/.scratch/` is used briefly for the one test that needs a folder inside the checkout).

### The console's GUI tests (`spec/neocloud/ui/`)

Playwright (Python, Chromium, headless) drives the real console of a NeoCloud node, found by `data-testid` only (convention in
`crates/neocloud/console/README.md`). One-off browser download (playwright 1.59 uses Chromium revision 1217, reused when cached):

```sh
spec/.venv/bin/playwright install chromium
spec/.venv/bin/pytest spec/neocloud/ui -q                   # headless; add --headed --slowmo 300 to watch
```

It needs `bun` (the console is built when `dist/` is older than its sources). More in `spec/neocloud/ui/README.md`.

Stories whose criteria are specified as Gherkin features next to the crate (`crates/neocloud/features/`, run by Karate with
`crates/neocloud/features/run.sh`) are not repeated here; `crates/neocloud/benchmarks/features/bench.py validate` reads both.

## Targets: local builds or the Docker images

`--target local` (the default) tests binaries built from the working tree, as above. `--target docker` tests the **images**
instead, so a run depends on neither your cargo target dir nor a database left on this machine:

```sh
spec/.venv/bin/pytest spec/neoc spec/neocloud --target docker               # images built from this tree, tagged spec-local
spec/.venv/bin/pytest spec/neocloud --target docker --image-tag edge        # the published ghcr.io/flying-dice/neoc:edge and /neocloud:edge
NEOC_IMAGE=neoc:ci NEOCLOUD_IMAGE=neocloud:ci spec/.venv/bin/pytest spec --target docker   # any references (also --neoc-image, --neocloud-image)
```

Images: given references (flags or `NEOC_IMAGE` / `NEOCLOUD_IMAGE`) are used as they are and pulled when missing; `--image-tag TAG`
(namespace from `NEOC_IMAGE_NAMESPACE`, default `ghcr.io/flying-dice`) names the published ones; otherwise both are built from the working
tree with `docker build` (cached, so unchanged sources cost seconds). Native-module libraries are always built from this tree, in the
`native-test` stage of the neoc Dockerfile (`--native-builder-image` / `NEOC_NATIVE_BUILDER_IMAGE` names a prebuilt one).

What runs where:

- **neoc** (`spec/neoc`): every invocation is `docker run --rm -i --init [-t under a pty] -v <pytest tmp root>:<same path> -w <cwd>
  --user <you> <neoc image> ...` (one seam, `harness/runner.py` + `harness/dockerrun.py`; a script of the same shape stands in for
  the binary where a test runs it itself). Compiled executables run in the image too (`--entrypoint`). Paths mean the same on both
  sides because the temp root is mounted at its own path.
- **NeoCloud, API and GUI** (`spec/neocloud`): every `Node` is a container of a Compose stack of its own: project `spec-<pid>-<n>`,
  `crates/neocloud/compose.yaml`'s Postgres plus the node as a service generated into an override next to it (it `extends` the shared
  `node`, so the image, health check and tmpfs are the fleet's), random free host port, ephemeral volumes. Nodes given
  `other.database()` join that stack (one Postgres, as the two-node cluster fixtures need). The compose dev defaults (cluster key,
  5 s budget, 64 MB heap, ...) are removed so a node starts with the product's defaults. `down -v` runs at the end of the session, on
  Ctrl-C and on SIGTERM; stacks of a killed run are swept at the next start. The `neocloud` CLI runs from the image on the stack's
  network (`node.cli(...)`, `node.binary`). Fake release hosts and the adapter sink run on the host and are reached as
  `host.docker.internal` (`extra_hosts: host-gateway`).
- Skipped in docker, each with its reason in the report: the embedded-Postgres node (signals, `postmaster.pid`; the embedded-Postgres
  container is covered by the Images workflow's `docker run` smoke test), `neocloud dev` (laptop mode, watches host folders), scaffold-then-host-`cargo`,
  the checkout-relative `neoc init`, and the loopback-node-does-not-warn check (a container listens on 0.0.0.0).
- The GUI part has a node of its own (`ui/conftest.py` overrides `node`), so what the API part deployed never shows in the screens' lists
  and counts. Playwright runs on the host against the published port.
- CI: `.github/workflows/spec.yml` builds the images from the commit, runs `neoc`, the API part and the GUI part with `--target docker`
  and uploads the `--spec-report` output.

## Layout

- `conftest.py`: fixtures (`neoc_bin`, `sandbox`, `native_libs`, `multi_library`, `ctor_library`, `panic_library`, `neoc_abi`, `checkout_dir`).
- `harness/runner.py`: `Sandbox` (write files, build zip/tar.gz, `neoc(...)`, `run(...)`, `eval(...)`, `script(source, *flags, args=...)` (`neoc run <flags> main.luau <args>`: neoc's flags go before the script, as every argument after it is the script's), `spawn(...)` under a pty with pexpect), `Result`, `flat()` (whitespace and frame bars collapsed, since neoc wraps its messages).
- `harness/traceability.py`: the plugin below. `harness/native.py`: native fixtures.
- `harness/target.py`: `--target local|docker` and the image references; `harness/dockerrun.py`: the `docker run` argv for neoc and the neocloud CLI;
  `harness/stack.py`: a node's Compose stack; `harness/embedding.py`: the embedding fixture (story 019, skips unless
  `NEOC_EMBEDDING_BIN` is set).
- `neoc/test_<story>_<slug>.py`: one file per story (a few stories have two, and some files cover two stories).
  `neocloud/`: the NeoCloud part, below.

## NeoCloud (`spec/neocloud/`)

`spec/.venv/bin/pytest spec/neocloud --ignore=spec/neocloud/ui -q [--spec-report]` (about 6 minutes: it waits one cron minute and starts
a dozen scratch nodes). Black box over a real node: `neocloud_bin` builds `target/debug/neocloud` (`NEOCLOUD_BIN` overrides,
the console build is skipped); `node` (session, open API, embedded Postgres in a temp dir), `node_b` (a second node on `node`'s
database), `auth_node` (API token), `limits_node` (1 s call, 16 MiB heap, 1 VM, 4 s idle, app domain `spec.test`), `native_node`
(`LUA_CPATH` naming the fixture module), `source_node` + `hosts` (fake GitHub- and GitLab-shaped release hosts built in the test),
`fresh_node` (one node per test). Tests use unique app names, so they share nodes. `helpers.py` holds `Node`, the package builders
and `FakeHosts`. Ports are free ports, never 8080. Valkey and Kafka tests run only when `NEOCLOUD_SPEC_VALKEY_URL` /
`NEOCLOUD_SPEC_KAFKA_BROKERS` name a service, otherwise they skip; `crates/neocloud/benchmarks/features/with-api-adapters.sh`
starts both and exports them (the Spec workflow does not). Console stories test the API behind each screen; the screens
themselves are covered by the GUI tests under `ui/`, a separate suite.

## Traceability

Every test carries `@pytest.mark.story("neoc", "007", ac=2)` (`ac=(1, 2)` for several criteria) and the criterion's own
words as its docstring. The plugin fails collection when a test has no marker, names a story file that is not in the
vault, or a criterion number the story does not have. `--spec-report` lists every criterion of every story of the
projects collected, with `NO TEST` for any criterion nothing covers.

Stories that have moved to Gherkin features (`crates/<project>/features/*.feature`, run by cucumber-rs with `cargo test`, not by
pytest) have no tests here, except a test that needs a terminal, which keeps its marker. The inventory (`bench.py validate`)
reads the features' `@story-<id>` and `@ac-<n>` tags, so `coverage.csv` lists their scenarios; `--spec-report` does not.

## Not-met and partly-met criteria

A criterion the vault's "Status today" says is not met (or the met part's remainder) is
`@pytest.mark.xfail(strict=True, reason="vault: Status today = ... ")` (or `vault vs code:` / `vault ambiguity:` where the vault
and code disagree or the vault is unclear). Strict: the day the code meets it the test fails with XPASS, which is the cue to
update the vault and delete the xfail. A criterion that cannot be driven through the binary is an explicit `pytest.skip` with the reason.

## Known sharp edges

- neoc's output is block-buffered when stdout is a file: tests that need to know a script is up have it write a marker file.
- A diagnostic frame shows the script's source line, so a "did it run" marker is built (`"RA" .. "N"`) to avoid matching the source.
- Modifying an embedded native library breaks its code signature and macOS kills the process, so the start-up ABI check of a compiled executable is a documented skip.
