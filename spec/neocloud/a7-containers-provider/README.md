# A7 Containers: a real, scoped Docker provider

Containers (`flying-dice/neocloud-containers` v0.1.0-recipe-preview.1, source `efb0bf5176c5`, release asset SHA-256
`bdef61491d53782b259871b781ee6f8de8c99bf5d75a4731badb602600337b5e`) saves and lists image recipes and answers its Docker route with
503 `docker-provider-unavailable`. [`../a7-collection`](../a7-collection) already proves the recipe, the registered launcher and that
503 baseline. This slice adds the missing piece: a deployed Containers revision that **enumerates and inspects a real container
through a real Docker provider**, and refuses every state in which it should not.

Alpha scope, stated plainly: **two Docker operations, list and inspect, on the containers that carry one operator-chosen label.**
Everything else a Docker manager does is not built and answers 501 (below).

| File | What it is |
|---|---|
| `provider.py` | The operator-side provider: a separate process, Python standard library, `127.0.0.1` only, bearer from the environment, refuses root. Runs only `docker version`, `docker ps` and `docker inspect`, as an argument list. |
| `patches/containers-provider.patch` | The whole app change, on top of the A7 port's registry patch: current module names, the Docker routes, the provider door, the access check. Two files: `main.luau`, `neocloud.json`. |
| `sealed/{.luaurc,loom.config.luau}` | The seal's project files: alias `@hyper -> ./native/hyper`, `allow = { "hyper" }`, `linux_x64`. |
| `port.py` | Verifies the pinned release and the Hyper release, applies both patches with no fuzz, adds the library, runs the production `neoc build` twice and requires identical bytes. |
| `test_provider.py` | 14 unit tests, no daemon: the null-labels regression (also through the real request handler), the endpoint rules, the Docker client's environment. `python3 -B -I test_provider.py`. |
| `check.py` | The acceptance: fresh node, real provider, real Docker, 11 steps. Reuses A6 Hyper's node harness and archive reader (`../a6-hyper/acceptance.py`). |

## How the app reaches Docker

```
caller --Bearer (access code)--> /apps/containers/api/containers
   --@hyper, 127.0.0.1, Bearer (provider token)--> provider.py --docker ps / inspect--> daemon
```

The app is sealed with the released Hyper library (`neoc-hyper-0.1.0-x86_64-unknown-linux-gnu.tar.gz`, SHA-256
`1bb54da5e7732fcd7923b17d533c26acd584360c941a377031ef414850f6811d`, library `9d17e93809e660be71778672a202ad8e3cda89e02df567a51daeeb73f8fd4530`)
and loads it as `@hyper` only where the operator granted `hyper`. The Docker socket is never reachable from an app. The historical
Bollard module (git `40728f96`, `evidence/legacy-vendor-40728f96.tar.gz`) was **not** used: porting a Rust Docker client into a native
module would hand the app the daemon's whole API, which is the exposure this slice is meant to avoid.

Operator configuration, all app secrets (`PUT /api/apps/containers/secrets/<NAME>`, which keep the sealed bytes the same):

| Secret | Meaning | Unset |
|---|---|---|
| `CONTAINERS_ACCESS_SHA256` | SHA-256 (hex) of the bearer a caller must send | every Docker route 503 `access-not-configured` |
| `CONTAINERS_PROVIDER_URL` | exactly `http://127.0.0.1:<port>`; any other value is refused by the app before a request | 503 `docker-provider-unavailable`, reason `not-configured` |
| `CONTAINERS_PROVIDER_TOKEN` | the provider's bearer; never returned or logged | as above |

Provider: `CONTAINERS_PROVIDER_TOKEN=<32+ chars> python3 -I provider.py serve --config provider.json`, with
`{"owner": "...", "scope_label": "neoc.containers.<name>", "scope": "<value>", "port": N}` and optionally `"socket"`.

**Docker endpoint.** One local Unix socket, `/var/run/docker.sock` unless `socket` names another absolute path. Before it listens,
the provider resolves the path and requires an existing Unix socket owned by root or by its own user; every Docker call then
carries an explicit `--host unix://<socket>` and `--config <an empty directory it owns>`, with an environment it builds itself
(`PATH`, and `HOME` = that directory). Any `scheme://` endpoint (`tcp://`, `ssh://`, `unix://`, `npipe://`), a relative path, a missing path
or a non-socket is refused at start. Ambient `DOCKER_HOST`, `DOCKER_CONTEXT`, `DOCKER_CONFIG` and every other `DOCKER_*` are ignored (the
start line says which were present), and `/api/docker` reports the endpoint in use. The harness uses the same socket the same way.

**Null labels.** Docker reports `Config.Labels: null` for a container with no labels; the scope test treats that as "no labels", so such a
container is invisible and its id answers exactly as a missing one (the first version raised on it).

## What it does, and what it refuses

| Route | Answer |
|---|---|
| `GET /api/docker` | the provider's health: Docker's own server version, the scope, `operations: ["list", "inspect"]` |
| `GET /api/containers` | the containers whose `<scope_label>` equals `<scope>`: id, name, image, image id, created, state, scope labels, network mode |
| `GET /api/containers/<id>` | one of them (12 to 64 hex digits): the above plus running, exit code, start/finish times, restart policy, privileged, read-only root, dropped capabilities, mount and published-port counts |
| write verbs on those | 405 `read-only` |
| logs, exec, start, stop, images, networks, volumes, `/api/exec`, `POST /api/recipes/<id>/build` | 501 `docker-operation-not-supported` |
| not authorized / not configured | 401 `unauthorized` / 503 `access-not-configured` |
| no provider, a non-loopback address, a closed port | 503 `docker-provider-unavailable` with `reason` `not-configured` / `not-loopback` / `unreachable` |
| `hyper` not granted | 403 `native-http-not-granted` |
| the provider rejects the app's credential | 502 `docker-provider-rejected-credential` |
| Docker cannot be reached | 503, `docker-unreachable` (never an empty list, never a 404) |

Scope is tested on Docker's own inspect output, for the list and again for an id: a container with another scope value, or with no
scope label, answers exactly as an id that does not exist. The answer carries the scope labels only (`neoc.containers.*`): no
environment, command, mount source or other label. Recipes, the launcher registration and their persistence are the pinned app's.

**Not supported, on purpose:** create, start, stop, restart, remove, exec, attach, logs, build, pull, image/network/volume
management, remote Docker hosts, a Docker socket in the app, a command line from a request. The product's full Docker manager
(build from a recipe, logs, lifecycle) is **not** delivered by this slice. Unchanged limits: the Containers page itself sends no
access code, so its availability card shows the 401 text (UI work is Beta); and `@neoc/http`/`hyper` grants are not host-scoped, so the
loopback rule is the app's own code, proven by the refusal rows, not a sandbox boundary.

## Run it

Linux or WSL with Docker, a built `neoc` and `neocloud`, GNU `patch`, Python 3, the image already local (`--pull never`; the check
starts nothing that needs a download), the two release archives, and on this WSL the per-process Postgres adaptations the other A7
slices record (`NEOCLOUD_POSTGRES_DIR`, `LD_PRELOAD=.../libstdc++.so.6`).

```sh
python3 -I check.py --scratch /tmp/neoc-alpha-a7c-$(date +%s) --neoc /tmp/neoc-alpha-target/debug/neoc \
  --neocloud /tmp/neoc-alpha-target/debug/neocloud \
  --containers containers-0.1.0-recipe-preview.1.tar.gz --apps apps-1.11.1.tar.gz \
  --hyper neoc-hyper-0.1.0-x86_64-unknown-linux-gnu.tar.gz --hyper-sha 1bb54da5e7732fcd7923b17d533c26acd584360c941a377031ef414850f6811d \
  --image alpine@sha256:6baf43584bcb78f2e5847d1de515f23499913ac9f12bdf834811a3145eb11ca1 --port 18160 --report report.json
```

The check starts **only** its four fixtures: three labeled `a7c.run=<run id>` (one carrying the provider's scope label, two decoys:
another scope value, no scope label) and one with none of our labels (plain Docker reports its labels as `null`; Docker Desktop adds
a `desktop.docker.io/wsl-distro` label, which the report records), with `--network none --read-only --cap-drop ALL --security-opt no-new-privileges --memory 32m --pids-limit
16 --restart no`, `sleep 300`. It removes those four by id and **never lists the daemon**, or inspects, stops or removes anything it did not start (the daemon is shared:
other workers' containers are neither read nor assumed absent). Residue is checked by the run label and by the four ids.

| Step | Proves |
|---|---|
| 0-1 | versions; no global hyper library; empty node `HOME`; the image is local; nothing carries this run's label |
| 2 | the sealed archive: label (name, `linux_x64`, entry, `allow = [hyper]`), every file against the label, `native/hyper.so` equal to the released library, the archive digest |
| 3 | six endpoints refused at start (`tcp://` to a documentation address and to loopback, `ssh://`, `unix://`, a missing path, a directory), none of them contacted; provider direct: 401 before routing (none/wrong/malformed/empty bearer); `exec`, `run`, `shell`, `agents`, `logs`, `images`, a socket path, traversal, a query: 404; write verbs 405; a body 413; decoys indistinguishable from a missing id; listens on `127.0.0.1` only (`/proc/net/tcp`), not root, token not on its command line; a short token refused at start; ambient `DOCKER_HOST`/`DOCKER_CONTEXT`/`DOCKER_CONFIG` (local paths that do not exist) are in its environment and its health still names the verified socket; **scope control:** a provider scoped to the other value lists only the decoy |
| 4 | fresh node: desktop first (registry empty), then Containers: exactly the seven declared built-ins plus `hyper` pending |
| 5 | access unset: 503 on six routes with no, the right and a wrong bearer; recipes (201, list, duplicate 409, invalid 400), homepage and registry (exactly the Containers launcher) work; access set: 401 for none/wrong/uppercase/short/malformed/non-Bearer; no provider: 503 `not-configured`; provider set, `hyper` withheld: 403, provider untouched |
| 6 | `hyper` granted, none pending: health equals Docker's version; the list is exactly the one container and **equals an independent `docker inspect`** field by field; inspect by full and 12-digit id likewise; decoys 404 identical to a missing id; malformed ids refused; 10 unsupported operations 501, the recipe build 501, 12 write-verb attempts 405, and the container unchanged; served revision equals the deployed one |
| 7 | eight addresses (documentation range, `localhost`, path, userinfo, https, `::1`, `127.0.0.2`, a name resolving to loopback) refused with the provider's counters unmoved; closed port; wrong credential (the provider counts each 401); a second provider on a real Unix socket nothing listens on (reported, 503, not an empty list); provider stopped, then restored |
| 8 | a sibling from the same bytes and secrets without `hyper`: live control route, 403 on every Docker route, provider untouched |
| 9 | stop and start the node on the same data, no deploy: same revision, grants, access check, recipe, registry, list and inspect equal to Docker; sibling still refused |
| 10 | `docker stop`: listed `exited` (137), inspect not running; after removal the app lists nothing, inspect is 404, none of the three ids remains |

## Result, 8 December 2026 (after Sol review): two clean instances, 11/11 steps each; Ruff 0.17.6 `--select F` clean; 14/14 unit tests

Environment: WSL2 Linux 6.6.87.2, `neocloud 0.3.0` and `neoc 0.3.0` debug builds (`/tmp/neoc-alpha-target/debug`; SHA-256
`ac0a3d59…bd38` and `a616ccf3…164c`), Docker 29.9.1 (Desktop, linux/amd64), Python 3.10.6, GNU patch 2.7.6, uid 1000, embedded
PostgreSQL 19.0. Ruff 0.17.6 (PyPI manylinux wheel, SHA-256 `aa3b0825�e5e4`). Ports 18184 and 18185, a new data directory, new provider credentials and a new access code per run.

| Recorded | Both runs |
|---|---|
| Docker endpoint | `unix:///run/docker.sock` (what `/var/run/docker.sock` resolves to), in the provider's health and the report |
| Tree SHA-256 (project) | `1a7a1cffcad5a6018d0c481d3766b774460dd81f049bcb9a6567a636438065bf` |
| Sealed `containers-0.1.0-recipe-preview.1-linux_x64.app.ntar` | `de1f1cdf7290e49767a75aaf84d2b29bf3ef422513234fcd3b1b7da7dd4a0a23`, two builds identical |
| Changed from the release | `main.luau`, `neocloud.json`; added `.luaurc`, `loom.config.luau`, `native/hyper.so`; `public/` and `image_reference.luau` are the release's bytes |
| Patches | registry `a397a6b7…cb26`, provider `af32aa7d…f7b2` |
| Served revision (deploy, first probe, after restart) | `ca5f7a41cc13310c`; desktop `5209ce58092dd579` |
| Grants | `neocloud:{http,sql,env}`, `@neoc/{hash,hex,hmac,tracing}`, `hyper`; none pending after the operator's grants |

Evidence, outside the repository: `F:/neoc-alpha/evidence/a7-containers/` (`report-i1.json`, `report-i2.json`, `run-i1.log`,
`run-i2.log`, `unit-*.log`, `ruff-before.log`, `ruff-after.log`, `run-check.sh`, `run-port.sh`, node and provider logs per run).

## Not shown

Logs, lifecycle, build, images, networks and volumes (501 by design); remote Docker; the page's own authentication; multi-node;
Windows or macOS (the Hyper release is Linux x86-64); a release build of the node; the provider's behaviour under a hostile local
user (it trusts the machine's loopback and its own bearer); coverage of `provider.py` (no unit suite: `check.py` drives it through
the real daemon).
