# spec: the requirements vaults as an executable acceptance suite

Black-box Luau suites (run by Lute; the console's Playwright suite is pytest) that drive the built `neoc` binary (and, in `spec/neocloud/`, a NeoCloud node) and encode the
acceptance criteria of the vaults in `crates/<project>/requirements/`. Expectations come from the vault, never from the code.

## Setup and run

The suites are Luau, run by the pinned Lute (story 030, "Repository tooling is Luau"); nothing else to install but `curl`
(the NeoCloud suite's HTTP client) and, for the terminal tests, `script` (macOS and util-linux ship both).

```sh
scripts/lute.sh run spec/run.luau neoc                       # builds target/debug/neoc once (cargo build -p neoc)
scripts/lute.sh run spec/run.luau neoc --spec-report          # story / criterion -> tests -> PASS FAIL SKIP table
scripts/lute.sh run spec/run.luau neoc --file test_007        # one story's file
scripts/lute.sh run spec/run.luau neoc "a refusal writes"     # tests whose `file::name` contains the text
scripts/lute.sh run spec/run.luau neocloud                    # the NeoCloud suite (API, MCP, CLI)
scripts/lute.sh run spec/run.luau neoc --list                 # list instead of run
scripts/lute.sh run spec/run.luau neoc --receipts out.json    # also write a machine-readable record (below)
scripts/lute.sh run spec/run.luau neoc --id 'neoc/test_004_refuse_clearly_without_a_terminal::the process exits with status 1'
```

The run exits 1 when a test fails and 2 when it cannot start (a test the requirements vault does not trace, or a spec file
missing from its suite's `index.luau`).

- `NEOC_BIN=/path/to/neoc` tests an existing binary instead of building one (`NEOCLOUD_BIN` likewise).
- `SPEC_SKIP_CARGO=1` skips the tests that run `cargo build --release` on a scaffolded crate or an example.
- Native-module tests build `crates/neoc-module/tests/fixture` with cargo into a temp target dir (once per run) and a
  few tiny C libraries with `cc`; they skip off Linux/macOS or without a C compiler. The examples tests
  (`neoc/test_examples.luau`, `neocloud/test_examples.luau`) build the two Rust examples in `examples/` the same way, with
  `cargo build --release`.
- Tests run in temp dirs (`$TMPDIR/w-spec-*`, removed at the end) with their own `HOME` and a scrubbed environment; nothing
  outside `spec/` is touched (`spec/.scratch/` is used briefly for the one test that needs a folder inside the checkout).
- Lute v1.0.0 has no stdin, signals, timeouts, background processes or terminal for a child, so `harness/proc.luau` runs
  every child under a small `/bin/sh` script (see its header). A terminal test types its answers ahead (`sandbox:tty(args,
  { typed = { "o" } })`) instead of conversing as pexpect did.

### The console's GUI tests (`spec/neocloud/ui/`)

Playwright (Python, Chromium, headless) drives the real console of a NeoCloud node, found by `data-testid` only (convention in
`crates/neocloud/console/README.md`). One-off browser download (playwright 1.59 uses Chromium revision 1217, reused when cached):

```sh
python3 -m venv spec/.venv && spec/.venv/bin/pip install -r spec/requirements.txt   # Python 3.9+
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
scripts/lute.sh run spec/run.luau neoc --target docker                    # images built from this tree, tagged spec-local
scripts/lute.sh run spec/run.luau neocloud --target docker --image-tag edge  # the published ghcr.io/flying-dice/neoc:edge and /neocloud:edge
NEOC_IMAGE=neoc:ci NEOCLOUD_IMAGE=neocloud:ci scripts/lute.sh run spec/run.luau neocloud --target docker   # any references (also --neoc-image, --neocloud-image)
```

Images: given references (flags or `NEOC_IMAGE` / `NEOCLOUD_IMAGE`) are used as they are and pulled when missing; `--image-tag TAG`
(namespace from `NEOC_IMAGE_NAMESPACE`, default `ghcr.io/flying-dice`) names the published ones; otherwise both are built from the working
tree with `docker build` (cached, so unchanged sources cost seconds). Native-module libraries are always built from this tree, in the
`native-test` stage of the neoc Dockerfile (`--native-builder-image` / `NEOC_NATIVE_BUILDER_IMAGE` names a prebuilt one).

What runs where:

- **neoc** (`spec/neoc`): every invocation is `docker run --rm -i --init [-t under a pty] -v <run's temp root>:<same path> -w <cwd>
  --user <you> <neoc image> ...` (one seam, `harness/runner.luau` + `harness/dockerrun.py`; a script of the same shape stands in for
  the binary where a test runs it itself). Compiled executables run in the image too (`--entrypoint`). Paths mean the same on both
  sides because the temp root is mounted at its own path.
- **NeoCloud, API and GUI** (`spec/neocloud`): every `Node` is a container of a Compose stack of its own: project `spec-<pid>-<n>`,
  `crates/neocloud/compose.yaml`'s Postgres plus the node as a service generated into an override next to it (it `extends` the shared
  `node`, so the image, health check and tmpfs are the fleet's), random free host port, ephemeral volumes. Nodes given
  `other.database()` join that stack (one Postgres, as the two-node cluster fixtures need). The compose dev defaults (cluster key,
  5 s budget, 64 MB heap, ...) are removed so a node starts with the product's defaults. `down -v` runs at the end of the session; Lute cannot trap Ctrl-C or SIGTERM, so a watcher shell started with the first stack
  runs it (and removes the scratch folder) when the runner dies for any reason, and stacks of a killed run are swept at the next start. The `neocloud` CLI runs from the image on the stack's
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

- `run.luau`: the runner (`neoc` or `neocloud`, options above). `harness/spec.luau`: the framework (registration,
  assertions, fixtures, traceability to the vault, `--spec-report`). Each suite's `index.luau` lists its spec files.
- `harness/fixtures.luau` (neoc) and `neocloud/fixtures/init.luau`: the fixtures, read off the test's `t` as calls
  (`t.sandbox()`, `t.neoc_bin()`, `t.native_libs()`, `t.node()`, ...).
- `harness/runner.luau`: `Sandbox` (write files, build zip/tar.gz, `neoc`, `run`, `eval`, `script(source, flags, { args = ... })`
  (`neoc run <flags> main.luau <args>`: neoc's flags go before the script, as every argument after it is the script's), `tty`
  under a pseudo-terminal), `Result`, `flat()` (whitespace and frame bars collapsed, since neoc wraps its messages).
- `harness/proc.luau`: processes and files. `harness/archive.luau`: zip and tar.gz writers. `harness/native.luau`: native fixtures.
- `harness/target.luau`: `--target local|docker` and the image references; `harness/dockerrun.luau`: the `docker run` argv and
  wrapper script for neoc and the neocloud CLI; `harness/stack.luau`: a node's Compose stack; `harness/embedding.luau`: the
  embedding fixture (story 019, skips unless `NEOC_EMBEDDING_BIN` is set; `harness/embedding-build.luau OUTPUT` builds it).
- `neoc/test_<story>_<slug>.luau`: one file per story (a few stories have two, and some files cover two stories).
  `neocloud/`: the NeoCloud part, below.
- Still Python, for the console's Playwright suite only (`neocloud/ui`, see `revisit.md`): `conftest.py`, `harness/*.py`,
  `neocloud/helpers.py`, `neocloud/dockernode.py`, `neocloud/conftest.py`, `requirements.txt`.

## NeoCloud (`spec/neocloud/`)

`scripts/lute.sh run spec/run.luau neocloud [--spec-report]` (about 6 minutes: it waits one cron minute and starts
a dozen scratch nodes). Black box over a real node: `neocloud_bin` builds `target/debug/neocloud` (`NEOCLOUD_BIN` overrides,
the console build is skipped); `node` (session, open API, embedded Postgres in a temp dir), `node_b` (a second node on `node`'s
database), `auth_node` (API token), `limits_node` (1 s call, 16 MiB heap, 1 VM, 4 s idle, app domain `spec.test`), `native_node`
(`LUA_CPATH` naming the fixture module, which the node must no longer read), `source_node` + `hosts` (fake GitHub- and GitLab-shaped release hosts built in the test),
`fresh_node` (one node per test). Tests use unique app names, so they share nodes. `helpers.luau` holds `Node` (HTTP through
`curl`), the package builders and `FakeHosts`. Ports are free ports, never 8080. Valkey and Kafka tests run only when
`NEOCLOUD_SPEC_VALKEY_URL` / `NEOCLOUD_SPEC_KAFKA_BROKERS` name a service, otherwise they skip;
`crates/neocloud/benchmarks/features/with-api-adapters.sh` starts both and exports them (the Spec workflow does not). Console
stories test the API behind each screen; the screens themselves are covered by the GUI tests under `ui/`, a separate suite.

## Traceability

Every test carries `{ story = { "neoc", "007" }, ac = 2 }` (`ac = { 1, 2 }` for several criteria; `also = { { "neoc", "021", 5 } }`
for a second story) and the criterion's own words as a comment. The runner stops before any test when a test has no story, names a
story file that is not in the vault, or a criterion number the story does not have. `--spec-report` lists every criterion of
every story of the projects collected, with `NO TEST` for any criterion nothing covers.

Stories that have moved to Gherkin features (`crates/<project>/features/*.feature`, run by cucumber-rs with `cargo test`) have no
tests here, except a test that needs a terminal, which keeps its marker. The inventory (`bench.py validate`) reads the features'
`@story-<id>` and `@ac-<n>` tags, so `coverage.csv` lists their scenarios; `--spec-report` does not.

## Not-met and partly-met criteria

A criterion the vault's "Status today" says is not met is a test with `skip = "vault: Status today = ..."` in its meta (there is no
strict xfail in the Luau runner), so the test is listed and the vault stays the place that says it is unmet; none is needed today.
A criterion that cannot be driven through the binary is an explicit `t:skip(reason)`.

## Known sharp edges

- neoc's output is block-buffered when stdout is a file: tests that need to know a script is up have it write a marker file.
- A diagnostic frame shows the script's source line, so a "did it run" marker is built (`"RA" .. "N"`) to avoid matching the source.
- Modifying an embedded native library breaks its code signature and macOS kills the process, so the start-up ABI check of a compiled executable is a documented skip.
- A child killed by a signal is status 128 + N (Lute can report it as 0; `proc.run` never does).
