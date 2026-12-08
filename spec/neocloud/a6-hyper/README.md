# A6: a sealed app with a vendored native module (Hyper)

Alpha A6 ([plan](../../../plans/alpha-beta-rc1.md)), Hyper slice. Skills proves the built-in `@neoc/yaml`; this slice
proves what a built-in cannot: an app that **carries its own native library** in its `.app.ntar`, loads it only under an
explicit grant, and a sibling from the same artifact **without** the grant is refused. YAML is not involved here.

| Path | What it is |
|---|---|
| `app/` | The whole app: `main.luau`, `.luaurc` (`@hyper` -> `./native/hyper`), `loom.config.luau` (`allow = { "hyper" }`, `linux_x64`). |
| `build.py` | `project`: verifies the Hyper release against a SHA-256 you give, checks its manifest, writes the project with `native/hyper.so`. `seal`: runs the production `neoc build` twice and requires identical bytes. |
| `acceptance.py` | The HTTP acceptance. Input: a built `.app.ntar`. Starts a loopback fixture and a fresh node, writes `report.json`. |
| `run.sh` | Build, seal and accept in one unique `/tmp/neoc-alpha-a6-hyper-run-*` folder, log in `run.log`: `run.sh <release.tar.gz> <neoc> <neocloud> [port]`. |

## The app

`GET /health` (control), `GET /config` (are the operator secrets set), `GET /fetch?run=<id>[&which=dead]`.
`/fetch` calls `hyper.get(<operator URL>/probe/<id>, { timeout, follow_redirects = false, headers })` and answers
`{ status, body, url, fixture }`, or `502 { kind, message }` for a typed Hyper error. The library is `require`d when
`/fetch` runs, not as the app loads, so an app without the grant still loads and serves `/health`; only the call that
needs the library is refused.

The operator gives the app its target as the secrets `HYPER_FIXTURE_URL` and `HYPER_DEAD_URL` (`PUT
/api/apps/<app>/secrets/<NAME>`): the manifest `vars` live in the sealed bytes, and the sealed bytes must not depend on
a per-run port. A secret is the one operator-set value that does not change the digest.

## Run it (Linux, or WSL)

Inputs the artifact's owner provides (Hyper's release is not in this repository; the pin is an argument, not a constant):

```
python3 -I build.py project --out /tmp/neoc-alpha-a6-hyper-proj --release <neoc-hyper-X-x86_64-unknown-linux-gnu.tar.gz> --sha256 <release sha>
python3 -I build.py seal --project /tmp/neoc-alpha-a6-hyper-proj/hyper-probe --neoc <neoc> --out /tmp/neoc-alpha-a6-hyper-dist --module-sha <library sha>
python3 -I acceptance.py --app /tmp/neoc-alpha-a6-hyper-dist-1/hyper-probe-0.1.0-linux_x64.app.ntar --binary <neocloud> \
    --module-sha <library sha> --scratch /tmp/neoc-alpha-a6-hyper-<unique>
```

If you already have the sealed `.app.ntar`, skip the first two. The equivalent builder command, with the library from a
file, is `neoc build --project <dir> --target linux_x64 --out <dist> --sha256 linux_x64:native/hyper.so=<library sha>`.
On this machine the node also needs its Postgres workaround: `NEOCLOUD_POSTGRES_DIR=/tmp/neoc-alpha-postgres` and
`LD_PRELOAD=/usr/lib/x86_64-linux-gnu/libstdc++.so.6` (both pass through; `LUA_*`, `NEOC_*` and `LD_LIBRARY_PATH` do not).

Port 18148 (loopback), data under `--scratch` (a new `/tmp/neoc-alpha-a6-hyper-*`), an empty `HOME`. The only network is
127.0.0.1: the node and the fixture, which answers `203` with a per-run marker and records each request. The run passes
only when every step passes; the first failing step is the report's `blocked_at`.

| Step | Proves |
|---|---|
| 0 | No hyper library is installed globally: empty `HOME`, no `LUA_CPATH`, none in the system library folders. |
| 1 | Archive label (name, version, `linux_x64`, runtime, ABI, entry, `allow`), every file against the label, `native/hyper.so` SHA-256 equal to `--module-sha`, the archive's SHA-256. |
| 2 | The production node admits the file; exactly `neocloud:http`, `neocloud:env`, `hyper` are pending. |
| 3-4 | Operator secrets and grants; `hyper.get` returns status 203 and the marker; the fixture recorded exactly one real GET carrying this call's header. |
| 5 | A closed loopback port gives a typed error; the fixture saw nothing more. |
| 6 | Served revision is the deployed one; where the node exposes its record of the archive digest, it equals the archive's. |
| 7 | A freshly deployed sibling (same file, same secrets, no `hyper` grant): `/health` 200, `/fetch` 403 with `permission denied for module "hyper" ... isn't granted to hyper-sibling`, fixture saw no request for it. |
| 8 | Restart on the same data, no deploy: same revisions, same digest, a new real GET, sibling still denied with no request. |


## Result, 8 December 2026: PASSED, steps 0 to 8, on the real Hyper release

Run `run.sh` (one unique scratch, `/tmp/neoc-alpha-a6-hyper-run-2JKZhT`, 8.9 s) with the production WSL binaries
`/tmp/neoc-alpha-target/debug/neoc` and `.../neocloud` (`neocloud 0.3.0`, ABI `neoc-module/1 luau/740 mlua/0.12.2`).
Evidence: `evidence/a6-hyper-run-2JKZhT-{report.json,project.json,node-1.log,node-2.log}` and `evidence/a6-hyper-run-2JKZhT.log`.

| Pin | Value |
|---|---|
| Hyper release (`neoc-hyper-0.1.0-x86_64-unknown-linux-gnu.tar.gz`) | `1bb54da5e7732fcd7923b17d533c26acd584360c941a377031ef414850f6811d` |
| Library `native/hyper.so` | `9d17e93809e660be71778672a202ad8e3cda89e02df567a51daeeb73f8fd4530` |
| Sealed `hyper-probe-0.1.0-linux_x64.app.ntar` (SHA-256 of the tar) | `c0c719a3af3b2f6c1312c24777caa610365256e44ad27b9e4681f7bd43e55fe7` |
| Label | name `hyper-probe`, version `0.1.0`, target `linux_x64`, runtime `0.3.0`, ABI as above, entry `main.luau`, `allow = ["hyper"]` |
| Served revision (probe, and again after restart) | `dfb467e8b44e4586` |

What was observed:

- **Seal:** two `neoc build` runs gave identical bytes (`cmp`), and the archive digest equals the earlier coordinator run's.
- **Admission:** a fresh node admitted the file without running it; exactly `neocloud:http`, `neocloud:env`, `hyper` were pending.
- **Real call:** after the operator set the two secrets and the three grants, `/fetch` returned status `203` and the body
  `a6-hyper-f5460e222afcd076:/probe/r1` through `hyper.get`. The fixture (127.0.0.1 only) recorded that one GET, with the
  `x-a6-run: r1` header, from 127.0.0.1.
- **Typed error:** a closed loopback port gave `{ kind = "connect", message = "tcp connect error: Connection refused (os error 111)" }`; the fixture saw nothing.
- **Sibling:** `hyper-sibling`, deployed fresh from the same file with the same secrets and every grant but `hyper`, served
  `/health` 200 (live) and refused `/fetch` with 403. The assertion reads the raw `error` string, which is:
  `require: permission denied for module "hyper" at NeoCloud paths:5 — native module hyper isn't granted to hyper-sibling: grant it on the app's Environment page, or with the grants API` (plus a stack trace). The fixture recorded no request for it.
- **Restart:** the node was stopped and started on the same data with no deploy. Both apps served again, the probe's revision was
  `dfb467e8b44e4586` again, a new real GET (`/probe/r3`, marker unchanged) returned `203`, and the sibling was still refused.
  Across the whole run the fixture saw exactly two requests, `/probe/r1` and `/probe/r3`: none for the closed port and none for the denied sibling.
- **No global library:** the node ran with an empty `HOME`, no `LUA_*`, `NEOC_*` or `LD_LIBRARY_PATH`, and no hyper library was in
  the system library folders. The only copy the node could load was the one inside the archive. (`LD_PRELOAD` and
  `NEOCLOUD_POSTGRES_DIR` passed through: they are this machine's Postgres workaround, not a module path.)

Limits of what this shows:

- **The node does not expose the archive digest.** Step 6 read `GET /api/apps`, `/api/apps/<app>/deployments` (200),
  `/api/apps/<app>` (405) and `/api/apps/<app>/revisions` (404): no `digest` key and the archive's SHA-256 appears in none of
  them. The digest is therefore verified from the archive's bytes, not from the API.
- **The linkage that persisted** is the revision id: `dfb467e8b44e4586` for the probe before and after the restart, for the
  sibling (the same bytes under another app name), and for an earlier coordinator run on fresh data with the same archive.
  So the same archive gave the same revision on three deployments. That is consistent with the node deriving the revision
  from the artifact (its `NtarInfo` records the digest), but this run did not read the stored archive or the database, so it
  does not prove the stored bytes. After the restart the node log says each app was `loaded_from="cache"`; what that cache
  holds was not inspected.
- One node, one Linux x86_64 target, a debug build, one run. The fixture's `203` and marker show the response came from this
  run's fixture; `hyper.post` and `hyper.request` are not exercised.

## What was fixed in the harness

The earlier run stopped at step 7 on a false negative: the assertion searched `json.dumps(body)`, which escapes the quotes
around `"hyper"`, so the exact denial string was not found. It now checks the raw `body["error"]` string. Step 6 reads four
routes instead of one. Nothing else changed between the two runs, and the run that passed starts from a new data directory.

## Assumptions, now checked

- Grant name `hyper`, library `native/hyper.so`, alias `@hyper`: confirmed by the label, the pending list and the call.
- `hyper.get(url, opts)` returns `(response, nil)` or `(nil, err)`: confirmed (`response.status`, `.body`, `.headers`, `.url`;
  `err.kind`, `err.message`). `follow_redirects = false`, `timeout` and `headers` options were accepted.
- `neoc build` does not carry `neocloud.json`; the node takes the app's modules from the label, so the app has none.
