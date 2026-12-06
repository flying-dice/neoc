# NeoCloud features (Karate v2)

NeoCloud's executable specs are Gherkin `.feature` files, one per requirements story (`../requirements/stories/`), run by
[Karate](https://github.com/karatelabs/karate) v2 against a built `neocloud` as a black box. One runner for both surfaces:

| surface | features | what the steps do |
|---|---|---|
| the HTTP API | `features/*.feature` (here) | Karate's own `url`/`path`/`method`/`status`/`match` |
| the console | `../console/features/*.feature` | Karate UI: headless Chrome over the DevTools protocol, elements by `data-testid` |

```sh
crates/neocloud/features/run.sh                      # every feature (builds neocloud and its console unless NEOCLOUD_BIN is set)
crates/neocloud/features/run.sh crates/neocloud/console/features   # one folder or file, paths from the repo root
crates/neocloud/features/run.sh -n "right token"     # Karate options pass through (-n scenario name, -t tags)
```

Needs Java 21 and, for the console, Chrome or Chromium (`KARATE_CHROME_EXECUTABLE`, `KARATE_CHROME_ARGS`,
`KARATE_HEADED=1` to watch). `run.sh` downloads the pinned `karate-2.1.4.jar` once into `~/.cache/neocloud-features`
(checked against its SHA-256), starts an open node and a token node with their embedded Postgres in a temp dir, runs
Karate with `karate-config.js` and, however the run ends, stops the nodes, waits for them and then removes their data.
Reports go to a fresh `run.XXXXXX` directory under `target/karate-reports/` (or `$KARATE_REPORTS`); a run creates its own
directory and never deletes what is already there.

`NEOCLOUD_IMAGE=<tag>` runs the same features against a built image instead of a binary (`docker build -f
crates/neocloud/Dockerfile -t <tag> .`): each node is a container of it, with the image's own embedded Postgres in the
container's own volume, published on a loopback port Docker picks, and removed (with its volume) however the run ends. CI
does this when an image or the NeoCloud spec is affected, and runs the debug binary otherwise. `test_run.py` tests the launcher
itself (`python3 -m unittest discover crates/neocloud/features`).

The nodes start with a scrubbed environment (nothing inherited but `PATH`; their `HOME`, temp dir and data are in the
run's temp dir), and `run.sh` refuses to start if the caller has a backing service configured (`DATABASE_URL`,
`NEOCLOUD_DATABASE_URL`, `NEOCLOUD_VALKEY_URL`, `NEOCLOUD_KAFKA_BROKERS`, `PG*`, `NEOCLOUD_SPEC_*` ...), because the
scenarios write. A run fails when no scenario ran (a name or tag filter, or a folder, that selects nothing) and when a
path it is given matches no feature file; a green run prints how many scenarios ran.

`karate-config.js` is the only place that knows where the nodes are (`nodeUrl`, `authUrl`, `authToken`, `nodeName`), that the
browser is headless, and how a feature names an element (`t("token-input")` is `[data-testid="token-input"]`).
`support/deploy.feature` deploys an app through the control API for the scenarios that need one. A scenario needs no
other setup, names its apps uniquely and never relies on another scenario's leftovers.

Tags: `@story-NNN` on the feature, `@ac-N` (or `@ac-SSS-N` for a criterion of another story) on each scenario;
`crates/neocloud/benchmarks/features/bench.py validate` reads them into the coverage matrix.

## Timing

Timing is a feature. A story's performance expectation is a scenario step in the user's voice ("As a user I expect it to
respond within N ms"), asserted in the feature by the same runner, so a migrated story keeps its timing coverage here
instead of in the pytest timing lanes (which stay for the stories not yet migrated).

- One request: `And assert responseTime < N` (Karate's `responseTime`, in ms).
- Several steps, or the console: `* def started = now()` before the user's action, `* eval within(started, N)` after the
  result is on screen (both defined in `karate-config.js`; `within` fails the scenario with the time taken and the budget).
  The console's clock runs from the action to the visible result.

A budget is `max(100, ceil(5 x M))` ms, where M is the accepted GitHub median call time of the pytest test the scenario
replaced (`benchmarks/features/references/{neocloud-api,neocloud-ui}.json`): five times the measured median leaves room for a
shared runner, and 100 ms is the floor. The comment beside each budget names the test and its median. `bench.py validate` lists
a scenario with a budget step in `coverage.csv` under "specs timed by a feature budget", not under "specs without accepted
timings". To tighten or relax a budget after a new accepted measurement, change the number and the comment together.
