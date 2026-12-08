# A7 pinned app collection (first slice)

Builds each app's deployable archive from its **pinned input**, applies a **reviewable, versioned patch** where the app needs
one, and checks the result on a fresh node, twice from scratch. Nothing is read from `target/local-apps` or from an earlier
deployment.

- `pins.json`: per app the repo, tag, source commit, asset name, asset SHA-256, deploy file name, patch and expected launcher
  (`title`, `url`); `templates` (source-only pin: the SHA-256 of each file of `app/` at the commit); `controls` (negative
  checks); `deferred` (everything not run, with the reason).
- `patches/<app>.patch`: the migrations. Notes, Notebooks, Projects and Todos: `lib:json`/`lib:unicode` →
  `@neoc/json`/`@neoc/unicode`, in imports and manifest `apis` together. Containers: a registry allowlist
  (`kv://apps/registry`) and a `pcall`'d `put("containers", …)` in the style of Keychain and Calculator. App template:
  names the instance `a7-template-app`. Nothing else changes.
- `collect.py`: Python standard library only.

## Prerequisites and commands

GNU `patch` (2.7.6 used) and GNU `tar`, Python 3 (downloads use `urllib`), a built `neocloud`, and on this WSL
the per-process embedded-Postgres adaptations: `LD_PRELOAD=/usr/lib/x86_64-linux-gnu/libstdc++.so.6` and
`NEOCLOUD_POSTGRES_DIR=/tmp/neoc-alpha-postgres` (the report records both, and the SHA-256 of the preloaded library).

```sh
python3 -I collect.py build --scratch /tmp/neoc-alpha-a7-X --cache <downloaded assets> [--cache <more>]   # no --cache: download
python3 -I collect.py check --scratch /tmp/neoc-alpha-a7-X --cache <dir> --binary <neocloud> --port 18137 [--instances 2] [--report f.json]
```

Patches are applied with `patch -p2 --batch --forward --fuzz=0 --no-backup-if-mismatch`, stdin closed. Any offset, fuzz, skip,
reject or non-zero exit stops the build, and so does any `lib:`/`vnd:` name left in a migrated app. The release bytes are
verified against the pin before extraction, extraction refuses unsafe members, and the repack is deterministic.

## What `check` does, per instance

Each instance gets a new exclusively created directory, rebuilds from the pins, and starts a node with a new data directory
(loopback only, random control token in memory). Then:

1. `GET /api/apps` is empty; after installing `apps` it lists only `apps` and the desktop registry is `[]`.
2. Deploys `apps` first, then the rest, with `--grant-declared`. Per app it records the live revision, and the exact
   `declared`/`granted`/`pending` grants, which must be the manifest's `apis`, all granted, none pending.
3. A failed deploy yields **blocked** rows for that app's service, assets, launcher and restart steps (not passes).
4. Negative control: the **original** Notes asset bytes (hash-checked against the pin) are refused naming `lib:json` and
   `lib:unicode`, leaving the node unchanged.
5. Each service action; the homepage's `x-neocloud-revision` must equal the deployed revision.
6. Each homepage's local `<script src>`/`<link rel=stylesheet href>` is fetched over HTTP: 200, JS/CSS content type, and bytes
   identical to the file in the deployed tree (27 assets across 7 apps; Apps, Calculator and the template reference none).
7. The launcher: the desktop registry equals exactly the expected `{key: {title, url}}` set, and each URL opens at its
   deployed revision.
8. Restart on the same data directory: every app is live again at the same revision without a redeploy, the registry and
   `/api/apps` are identical, and what was written (note, notebook note, project issue, todo, recipe) reads back.
9. Failure handling: `--instances` below 1 is refused (exit 2, with a failing report in place of any earlier one). Any earlier
   report is deleted before a run, and the report is written atomically at the end with `status`, `complete` and `fatal`.
   A build, start or restart error becomes an `error`/`fail` row, keeps the rows already earned, and marks every step it
   prevented `blocked`. The exact launcher assertion covers every *planned* launcher: if any planned deploy failed it is
   `blocked`, never a pass for only the surviving apps. Exit is 0 only when every row passes.
10. After both instances: archive digests, tree digests, revisions, grants and outcomes must be equal across them.

## Result (final run: 2 clean instances × 46 rows, 92/92 pass, 0 differences)

Environment: Linux WSL2 (6.6.87.2, glibc 2.35), `neocloud 0.3.0` debug build, binary SHA-256 `baf32317…54b9`,
embedded PostgreSQL 19.0 (`PG_VERSION` 19), Python 3.10.6, GNU patch 2.7.6, GNU tar 1.34. Full commands, per-app digests
(asset, original tree, patched tree, deployed archive, patch), revisions and grants are in the report JSON.

| App | Pin | Archive | Revision | Check |
| --- | --- | --- | --- | --- |
| apps | v1.11.1 | as released | `5209ce58092dd579` | registry lists exactly the 8 registering apps; each opens |
| calculator | v1.2.0 | as released | `10d4a1200ce50d07` | `2 + 3 * 4` → 14 |
| notes | v1.7.0-rc.1 | patched | `a0b9ca118aa8c7d2` | create, write, read back by id and on the board; agent note |
| notebooks | v0.1.0-rc.2 | patched | `83a15e65fb2947a7` | notebook and note in the workspace and by title |
| projects | v0.1.0-rc.1 | patched | `95b74f523bdee6f9` | project and issue in the workspace |
| todos | v0.1.1 | patched | `56e794023adf3cd4` | list and task on the board |
| containers | v0.1.0-recipe-preview.1 | patched (registry) | `8f6a837559164adc` | recipe saved and listed; **launcher registered** |
| keychain | v0.1.0-preview.1 | as released | `612ae73e0ba2c251` | capabilities answer |
| telemetry | v0.1.0-logs-preview.1 | as released | `1f8ec3748f6daedd` | health must equal exactly `{status: ok, logs: operator-api, traces: unavailable}`; the operator logs hold at least one real record (non-empty message, known level, the deployed revision, node, time): observed `[info] deployed 1f8ec374…` |
| a7-template-app | template `2990a716d041` | patched (name) | `1ccce82349c0e45b` | `/` and `/api/health` → `{status: ok}` |

**Not provider passes.** Containers' Docker route returns 503 `docker-provider-unavailable`; Keychain declares
`credential_access: false`; Telemetry health says `traces: unavailable`. They are recorded as baseline observations in the
rows, not as provider capability. Docker, credentials and traces capabilities remain unimplemented and untested.

## Not done (see `deferred` in `pins.json`)

Agents and DNS (migration of `url`/`unicode`/`hash`/`hex`/`hmac` plus owned test credentials and fixtures), Skills (vendored
YAML module, A3/A6), Pages, Processes, Services, Terminal (provider capabilities), and every provider capability above. The
Windows host was not run. The harness is not registered in `spec/neocloud/index.luau`, and the requirements/docs for A7 are
not updated.

The template pin is by per-file digest at the commit because the plan gives no release asset; GitHub's generated tarball
bytes are recorded as observed, not pinned.
