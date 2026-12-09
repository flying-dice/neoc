# A7 host slice: Processes, Services and Terminal

Builds app revisions of the three pinned host apps and checks them, on a fresh loopback node, against **a real
operator-configured Linux provider** that this slice also provides. Nothing is simulated: where this host cannot give a
real answer the row says `blocked` and why. A 503 "provider unavailable" is a **refusal** result and is never counted as
the service working.

| Pin | Source commit | Requirements read |
| --- | --- | --- |
| [neocloud-processes](https://github.com/flying-dice/neocloud-processes) | `dd48abc530f0ec09e7b479b530f6328dbeb72383` | `requirements/designs/003-neocloud-migration.md` |
| [neocloud-services](https://github.com/flying-dice/neocloud-services) | `cbf9b678eefebb026028622adf8f858f1278c196` | `requirements/designs/003-neocloud-migration.md` |
| [neocloud-terminal](https://github.com/flying-dice/neocloud-terminal) | `b373ffac76b03d518028ed6522bc61113388044b` | `requirements/designs/003-neocloud-migration.md` |

Each design states the same provider requirement: an operator-installed, granted provider scoped to the node, no agent
surface, no generic exec/run endpoint, no privilege elevation. The pinned apps are 503 stubs, so each needs a **revision**
that calls a provider, and a UI changed to match.

## What is here

| Path | What |
| --- | --- |
| `provider/host_provider.py` | The provider: a separate process the operator starts (stdlib, Linux). 127.0.0.1 only, bearer-authenticated by the SHA-256 in its config, refuses to run as root. |
| `provider/fixture-terminal.sh` | The operator-selected terminal command for the test: a fixed fixture (`size`, `uid`, `exit`, `bg`, a `WINCH` trap, echo). Not a shell. `bg` starts one fixed `sleep 300` that ignores SIGHUP. |
| `revisions/_shared/{auth,provider,relay}.luau` | Shared by the three apps: access-code check, the one door to the provider (`@neoc/http`, loopback-only by the app's own rule), and the mapping of provider answers to app answers. |
| `revisions/<app>/` | `main.luau`, `neocloud.json`, `public/` for each app: full-file overlays on the pinned `app/` tree. |
| `pins.json` | Per-file SHA-256 of each pinned `app/` tree, the Framework7 package integrity, the desktop release pin. |
| `host.py` | `build`, `check`, `serve` (leaves everything running for a browser), `compare` (two reports: digests, revisions, grants, outcomes, inventories, and that the runs are distinct). |

`build` refuses a source whose files differ from the per-file pin, takes the missing `public/vendor/` Framework7 files from the
npm package whose `sha512` integrity each app's `package-lock.json` pins, refuses non-UTF-8 text (the node skips such a file with only
a warning), overlays the revision, and repacks deterministically. `check` and `serve` refuse a scratch directory that is not new or empty.

## How the provider is reached (existing NeoCloud support only)

No runtime or sandbox file is changed. An app's VM has no host access and a native module cannot load until an app carries one in
its `.app.ntar` (NEOC-768), so the apps use `@neoc/http` and secrets:

- the operator starts the provider with its own config (its bearer's SHA-256, fixture processes, a service allowlist and manager, the one
  terminal command) and sets three secrets per app with `neocloud secret set`: `ADMIN_TOKEN_SHA256`, `PROVIDER_URL`, `PROVIDER_TOKEN`;
- the grants are exactly the declared ones: `neocloud:{http,env}`, `@neoc/{http,hash,hex,hmac}`; nothing pending;
- `provider.luau` refuses any URL that is not exactly `http://127.0.0.1:<port>` before it sends anything, sends only fixed `/v1/...` routes
  and never a path, method or body taken from a request;
- **the `@neoc/http` grant itself is "any host"**, so the loopback rule is the app's own code, proven by the refusal rows, not a sandbox boundary.

### What the provider answers (everything else is 404)

| Route | Scope |
| --- | --- |
| `GET /v1/machine` | boot id, kernel, CPUs, uptime, load, memory, from `/proc` |
| `GET /v1/processes` | the provider's own process tree (`process_scope: "tree"`), busiest first, ties by lower PID; names only; identity = boot id + PID + start time |
| `POST /v1/processes/<id>/{terminate,kill}` | only a child the provider started from its config and marked controllable, found by the identity it was given at start and signalled through its pidfd |
| `GET /v1/services[/<unit>]` | one record per allowlisted name: `ok`, `load`, `active`, `sub` (and `main_pid`, `enabled`), or `ok: false` with its own `error` and `load`; an unlisted name is 403; read-only |
| `POST /v1/sessions`, `GET .../output`, `POST .../input`, `POST .../resize`, `DELETE ...` | one session per window on the operator's one command; no options; input 4096 B, buffer 64 KiB, long-polled output, a 6 s lease, a cap of 2 |

### Process and PTY safety (review P1)

- **A child is named by a pidfd, not a number.** The provider takes `pidfd_open` on each fixture right after starting it and keeps its
  identity from that moment. `end()` finds the child by that identity; a number alone never selects anything. Signals go through
  `pidfd_send_signal`, which can only reach that process, never a later one given the same PID.
- **One reap, one lock.** Liveness is read from the pidfd (`select`, `waitid(P_PIDFD, WNOWAIT)`), which never reaps. Each child is reaped once,
  under its own lock, and every signal takes the same lock and is sent only while the child is unreaped. A fixture that ended on its own is
  reaped by the next snapshot under that lock, never left a zombie and never signalled afterwards. The pidfd is closed under that lock and
  nothing selects on it outside the lock (no use of a descriptor number that may have been reused).
- **PTY groups are signalled only while the leader is unreaped.** The command is a session leader, so an unreaped leader pins its group
  number. Teardown: SIGHUP to the group, a grace, SIGKILL to the group (a child that ignores SIGHUP, or a leader that did not listen), then the
  one reap. A leader that exits by itself stays unreaped (its status read with `WNOWAIT`) so the group stays named until teardown or the lease
  ends it. The master descriptor is closed only after the output thread has been joined; writes and resizes take the session lock and refuse
  once closed.
- **Resize is `TIOCSWINSZ` alone.** The kernel delivers SIGWINCH to the foreground group; the provider no longer sends its own.
- **Unchanged:** no arbitrary external PID (a process that is not an owned, controllable child is 403, whoever owns it), no generic command
  or run endpoint, no agent surface.

### Services: two backends, one record shape

- `manager: "systemd"`: `systemctl show` per allowlisted unit. `LoadState` other than `loaded` (which `systemctl show` answers 0 for) is a failed
  lookup, not a status. **Never run against a unit in this environment** (see the blocked row).
- `manager: "windows-scm"`: the Windows Service Control Manager of the machine this Linux runs on, for a Linux provider that serves a
  Windows host, through WSL interop: one fixed `powershell.exe` command that runs `Get-CimInstance Win32_Service` (a query) for the exact allowlisted
  names. It never calls `sc.exe`, `Start-Service`, `Stop-Service`, `Set-Service` or anything that changes a service, runs with the provider's own
  inherited Windows token (no elevation is requested; that token was not inspected), and refuses at start any name that is not a plain service name (`[A-Za-z0-9_.-]{1,64}`).

The recovered `neoc-vm-vnd/service_manager` crate (`F:/neoc-alpha/evidence/legacy-vendor-40728f96.tar.gz`, extracted to a scratch directory) was read as
a design reference only: exact-name matching, `LoadState=not-found` as a missing unit, a read-only `Win32_Service` query, and "signal only before reaped". Its
code was not built or run, and nothing in this slice's results comes from it.

## Run it

Prerequisites: Linux (WSL2 used), Python 3 (3.10.6; pidfd needs 3.9+ and a 5.4+ kernel), GNU `tar`, a built `neocloud`, and on this WSL the per-process
embedded-Postgres adaptations the other slices record. The Windows SCM check also needs WSL interop to `powershell.exe` and `sc.exe`.

```sh
python3 -I host.py check --scratch /tmp/a7-host-1 --binary /tmp/neoc-alpha-target/debug/neocloud --port 18177 --report report-1.json
python3 -I host.py check --scratch /tmp/a7-host-2 --binary /tmp/neoc-alpha-target/debug/neocloud --port 18177 --report report-2.json
python3 -I host.py compare report-1.json report-2.json
python3 -I host.py serve --scratch /tmp/a7-host-b --binary ...   # then drive a browser with the printed codes
```

## Results

Environment: Linux WSL2 6.6.87.2, `neocloud 0.3.0` debug build, Python 3.10.6, provider uid 1000 (not root), embedded PostgreSQL 19.0, Windows 11 host.
Two clean instances on one boot, **47 rows each** (21 refusal pass, 19 service pass, 1 service blocked, 6 native not-run or see-row; 1 of the
passes is the report scan), with distinct run IDs (`80fe3c0234ab397f`, `cb18e957607085f5`), scratch directories, data directories, provider and node PIDs.
`compare` printed `digests, revisions, grants, outcomes, distinct_runs, inventories` all `true`. Revisions: Processes `5b9196dcd4cb819f`, Services `f02733bbf83e0ea9`,
Terminal `914583d94f9f4c95`. Provider SHA-256 `aa7ac6b3…560e`. Reports and logs: `F:/neoc-alpha/evidence/a7-host/{report,run}-z1|z2`.

**Fresh state and inventory.** Before the node starts the data directory does not exist and nothing listens on its port; the node's `/api/apps` is `[]`, then
`[apps]`, then each revision added, and after a restart and at the end exactly `[apps, processes, services, terminal]`; an app never deployed answers 404 at each stage.

### 1. Absence and refusal (21 rows pass)

- **Pinned stubs** (baseline observation only): each deploys and its data route answers 503 `*-provider-unavailable`.
- **No access configured** 503; **no / wrong / malformed bearer** 401; **no provider configured** 503.
- **Provider the app must not use**, each reached from a working configuration so the swap is observed, with the provider's counters unchanged while refused: a documentation
  address, `localhost`, loopback with a path or userinfo, `https` are 503 *not on this machine's loopback*; a closed port 503 *not answering*; a wrong provider credential 502.
- **Provider direct:** 401s; `/v1/{exec,run,shell,agents,command,processes/start}` 404; socket `127.0.0.1` only; uid not root.
- **No generic or agent endpoint** across 3 apps x 9 paths; `POST /api/session` with `{command}` 422.
- **Services:** unapproved unit 403, bad name 422, start/stop/put/delete 404; **a Windows SCM allowlist that could carry a PowerShell fragment, a space, a path, or an unknown manager stops the provider at start** (4 cases, exit 1).
- **Terminal scoping:** another window 404; a changed access code leaves the old principal's session unreachable and the provider's lease reaps it.
- **Provider stopped:** all three apps 503 *not answering*; a new provider configured the same way brings them back.

### 2. App service operation (19 rows pass, 1 blocked)

- **Processes machine and snapshot:** facts equal `/proc`; fixtures listed with identities equal to an independent `/proc` read; only the provider's tree; busiest first.
- **Processes endings:** unconfirmed 422; observe-only, an unrelated `sleep`, the harness and the node 403 and alive; wrong start time or boot 409; TERMINATE then a repeat (409); a SIGTERM-ignoring
  fixture is not escalated by TERMINATE and ended by FORCE.
- **Processes lifecycle (new, P1):** eight concurrent TERMINATE/FORCE requests for one identity returned `[200, 409 x7]`: exactly one acted, the PID has no `/proc` entry (reaped once, no zombie). A fixture that ended
  by itself (its flag file appeared) is not listed, has no `/proc` entry and no zombie child of the provider remains.
- **Terminal session:** real PTY output, `size` 24 80 then 40 100 after resize, non-root uid, reconnect and replay, input and resize bounds, the cap, `exit` status 3 and 409 after it, teardown, lease reaping.
- **Terminal group (new, P1):** two sessions each started a background `sleep 300` that ignores SIGHUP in its own group. Resize 31x77 made the fixture's SIGWINCH trap print `winch: 31 77` with no signal from the provider.
  DELETE of A reaped its leader (no `/proc` entry) and killed A's child while B's group and an unrelated `sleep` were untouched. B's leader exited by itself (status 3 via `WNOWAIT`): it was held as an unreaped zombie
  while its child kept running; after the 6 s lease both were gone and the unrelated `sleep` was alive. A close racing 24 input, resize and output requests produced only 200/404/409, no 5xx, and the provider kept answering.
- **Services, Windows SCM (new, passes):** through a scoped provider with `manager: windows-scm` and the allowlist `EventLog`, `wuauserv`, `a7-no-such-service`: `EventLog` `loaded/active/running`, start `auto`, PID 4312; `wuauserv`
  `loaded/inactive/stopped`, start `manual`, PID 0; each equals an independent `sc.exe queryex` and `qc` read (state 4 and 1, PIDs, start types). `a7-no-such-service` is its own `ok: false, load: not-found` record with the other two
  still answering and `failed: 1`; the single-unit route exposes the same failure; `Dnscache` (a real service, not approved) 403; start/stop/put/delete 404; `sc.exe` reads of all three names are identical before and after. This is the
  Windows host's services, read-only with no elevation requested (the inherited Windows token was not inspected); it is not WSL's systemd.
- **Launcher, assets, restart, hygiene:** registry, 10 assets 200 with deployed bytes, restart keeps revisions and secrets. Hygiene (hardened) requires every read to answer 200 with its shape (registry list, `logs.lines`, `secrets` names, exactly the three
  operator secrets per app) and scans node.log, three provider logs, the registry, app logs, secret listings and **all 355 JSON answers the harness received** for each of 9 test credentials **raw and as SHA-256**, plus provider errors and tracebacks; the finished
  report is scanned the same way (`report-hygiene`). None found.
- **BLOCKED, not passed: approved systemd status.** `GET /api/services` and `/api/services/cron.service` are 503 *this host did not boot with systemd (`/run/systemd/system` is not a directory)*; independently `systemctl is-system-running` says `offline`.
  WSL settings were not changed. The systemd backend, and its per-unit `load/active/sub` assertions against an independent `systemctl show`, have never run against a unit.

**Browser** (real Chrome, 390 px, Playwright script kept in the scratch evidence): all 10 assertions passed on the final build in two runs; it caught three UI defects, all fixed (Processes cleared its "Ended" message; Terminal could reopen a session after End Session on a double refresh; and the safer teardown made a closing session
report `exited`, which the poll loop must ignore once End Session supersedes it). Text assertions only; screenshots were not reviewed.

### 3. Remaining native scope (not run; each is its own row in the report)

1. **The provider as a granted native module inside the app's sandbox** (NEOC-768, decision 040, in-progress A4 sealed app/runtime integration). Seam: a `native_provider` grant, the ABI/target check and the library load for these apps' `.app.ntar`; then `provider.luau` calls the module and this
   `/v1` contract and the rows above are its acceptance checks.
2. **An egress policy for `@neoc/http`** (a per-app host allowlist in the sandbox, a shared runtime file not edited here). Until then the loopback rule is app code.
3. **Approved service status through systemd** on a host that booted it (the blocked row). The Windows SCM backend covers Windows hosts' own services only.
4. Service registration and lifecycle control, per-process priority or limits: out of scope (status only; no privilege escalation).
5. Terminal over a stream (NeoCloud offers apps no WebSocket or streaming response yet; output is long-polled), clipboard and touch keys, scrollback beyond 64 KiB, a visual comparison with the approved pictures.
6. macOS and native-Windows providers (the Windows SCM backend is read through WSL interop, not a Windows-native provider).

## Not done here (outside this scope)

- The requirements and decisions in the three app repositories, `plans/alpha-beta-rc1.md`, `_docs` and `spec/neocloud/index.luau`: not edited. Acceptance criteria to record are the rows above.
- Pages, Agents, DNS, Skills: other workers' scopes.
