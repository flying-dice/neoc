# NeoCloud console: GUI acceptance tests

Being moved, story by story, to Gherkin features next to the console's README (`crates/neocloud/console/features/`, Karate UI,
`crates/neocloud/features/run.sh`). Story 037 AC4 (sign-in), 032 AC1 (the request runner) and the SQL page (032 AC4, 022 AC4)
are there already; what is left below is the Python suite until its stories move.

Playwright (Python, Chromium) drives the real console of a real `neocloud` node and checks the console-facing acceptance
criteria of `crates/neocloud/requirements/stories/`. Same rules as the rest of `spec/`: every test carries
`@pytest.mark.story("neocloud", "<id>", ac=<n>)` and its docstring quotes the criterion; a criterion the vault says is not
met would be a strict `xfail` with the vault's reason (none of the console-facing ones is, today).

```
cd spec
.venv/bin/pip install -r requirements.txt
.venv/bin/playwright install chromium        # once: the browser build for playwright==1.59.0 (revision 1217; reused when cached)
.venv/bin/pytest neocloud/ui -q              # headless
.venv/bin/pytest neocloud/ui --headed --slowmo 300 -k environment     # watch one
.venv/bin/pytest neocloud/ui --spec-report   # criteria, tests, outcomes
NEOCLOUD_BIN=target/release/neocloud .venv/bin/pytest neocloud/ui       # a binary you built
```

* `--target docker` runs the same tests against the neocloud image (`spec/README.md`); no bun or console build is needed then.
* The node fixtures are the NeoCloud part's (`../conftest.py`), except `node`: the GUI part has one of its own (`conftest.py`), so apps
  deployed by the API part never appear in the screens' lists and counts. `console_dist` runs `bun run build` in
  `crates/neocloud/console` when its sources are newer than `dist/` (a debug binary serves `dist/` from disk).
* Elements are found **only** by `data-testid` (`ui.t("module-row-neocloud-kv-remove")`, convention in
  `crates/neocloud/console/README.md`); text is asserted, never searched for.
* Cluster tests use nodes of their own (`fresh_node`), the release tests a fake release host of their own per test.
* Not covered here: the Settings dialog (no criterion in the vault), light/dark appearance (Storybook renders both).
