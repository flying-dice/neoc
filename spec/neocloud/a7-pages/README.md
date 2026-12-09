# A7 Pages slice: publish an approved folder, read-only, through Docker

Pages (`flying-dice/neocloud-pages`, source commit `aacca151375e`, no release) is waiting on "a node-operator-installed
capability" that can check an operator-approved folder and its index, serve it read-only through a managed HTTP server,
publish a port, remove the publication, and report health. This slice builds that capability and exercises it through the
ported scaffold. Editing site content is out of scope (the product itself never writes to a folder). UI redesign is Beta.

- `provider.py`: the operator-side provider. Python standard library only. A real Docker driver with a deny-by-default
  surface (below).
- `test_provider.py`: 37 tests against a real Docker daemon and the real pinned nginx image. No mocks.
- `pins.json`, `patches/pages.patch`: the two scaffold files at the pinned commit (git blob id and SHA-256) and the
  reviewable patch that makes them the Alpha app.
- `pages.py`: `build` (deterministic archive) and `check` (fresh node, provider, deploy, agent operations over the app's
  real HTTP routes).

## Requirements covered (from the pinned vault; the NeoCloud requirements files are owned by another worker)

| Pages requirement | Acceptance here |
| --- | --- |
| README: check an approved folder and its index exist | provider refuses a folder outside `roots` (403), missing (422), a file (422), without `index.html` or with an `index.html` that links out of the folder (422), and the root of a disk |
| README: serve the folder read-only | `--mount ...,readonly`, `--read-only` root filesystem; test writes into the web root from inside the container and fails; folder digest (paths, sizes, mtimes, contents) is identical before and after publish and remove |
| README: publish port, add and remove configuration | `POST /v1/sites` publishes `127.0.0.1:<port>:80` only (checked with `docker inspect`); `DELETE /v1/sites/<id>` removes the container and the listener |
| README: report health | `list_sites` returns per site `served` (running and `GET /` answers 200), `index_matches` (the body is the folder's `index.html`), `problem` (stopped, not answering, folder gone) and the `server` state; `/v1/sites/<id>/log` returns the server's own log |
| Index: Safety (removing never changes the folder; Pages only reads) | the digest check above, also through the app, for remove by id and by name |
| Design 001: `list_sites`, `add_site`, `remove_site` (id or name) | app routes `GET/POST /api/sites`, `DELETE /api/sites/<id>`, `DELETE /api/sites?name=`; agents cannot reach anything else (decision 001) |
| Limits: name 80, folder 1024, 100 sites | enforced in the provider; the app forwards the body unchanged, so the same words come back |
| Decision 009: Docker problems are reported, not raised | `list` answers 200 with `server.problem` when the provider, its credential or Docker is the problem |
| Decision 008: removing never touches the folder | see Safety |
| Deny by default (Alpha rule) | see below |

## Update: the sealed app carries `native/hyper.so` (closes the app-to-provider gap)

The earlier path above (`pages.py`, `@neoc/http`) is kept as the first baseline. The production path is now a sealed
`.app.ntar` that carries the released native Hyper client and reaches the provider only through it, under an explicit
native grant. No shared runtime API was added.

- `hyper_pages.py build|check`, `patches/pages-hyper.patch` (against the pinned scaffold `main.luau`), `sealed/.luaurc`
  (`@hyper` -> `./native/hyper`) and `sealed/loom.config.luau` (`allow = { "hyper" }`, `linux_x64`).
- Inputs: the Hyper release `neoc-hyper-0.1.0-x86_64-unknown-linux-gnu.tar.gz` (SHA-256 given on the command line,
  `1bb54da5e773...`) from which only the manifest check and `neoc-hyper.so` are used; the integrated `neoc build` and
  `neocloud` under `/tmp/neoc-alpha-target/debug`. Two builds give identical bytes.
- The app: `require("@hyper")` lazily (an app without the grant still loads); `hyper.request(method, origin .. path, ...)` to
  exactly `PAGES_PROVIDER_URL`, which must be `http://127.0.0.1:<port>` (checked in the app) and is set by the node admin as a
  secret, with `PAGES_PROVIDER_TOKEN`. The app takes no URL, path or header from a caller, so it is not a generic proxy.
  Provider answers are relayed as text; no secret is logged or returned. The provider gained `DELETE /v1/sites?name=` (the
  sandbox cannot parse JSON text, so remove-by-name moved into the provider; same label scope, 23 provider tests).
- Run (Linux/WSL, Docker, own scratch, protected 0700 `TMPDIR`, empty `HOME`):
  `python3 -I hyper_pages.py check --scratch /tmp/neoc-alpha-a7-pages-hyper-<unique> --binary <neocloud> --neoc <neoc> --release <tar.gz> --release-sha <sha> --cache <upstream-files>`
  (wrapper: `run.sh hyper <name>`).
- 14 steps, all passing: no global hyper and protected TMPDIR; archive carries the released library; deploy leaves exactly
  `@neoc/{hash,hex,hmac,json,tracing}`, `neocloud:{http,env}` and `hyper` pending; with `hyper` withheld the app loads and
  refuses every provider route (403 "not been granted", nothing published) and so does a sibling from the same bytes with the
  same secrets; granting `hyper` makes health `reachable`; wrong provider credential is `refused`, a non-loopback origin is
  refused by the app; unapproved folders (outside the root, `..`, `/tmp`, `/`, relative), port 80, `image`/`mount` fields,
  hostnames and a folder without `index.html` are refused with nothing created; the approved fixture is published, real
  nginx returns the fixture's marker, list reports `served`/`index_matches`/`read_only`, remove by id and by (percent-encoded)
  name leaves the folder digest unchanged; revoking `hyper` stops the app, restoring it works; a stopped provider is a
  reported, typed failure; no secret value in node, provider or app logs or the secrets listing.

What the native grant does and does not bound: `hyper` is an unrestricted HTTP client, so the grant lets the app *call out*;
what limits it to this provider is the app's own code (loopback-only, the configured origin, no caller-supplied target) and
the provider's credential and scope. The node does not enforce a per-app destination. Still open: the same no-registration,
supervision and Linux-only gaps listed below; hostnames, one shared server and a UI remain deferred.

## Hardening after independent review (cleanup, daemon, roots)

**Cleanup is by exact container id, never by derived name.** The blocker: a failed `docker run --name <owner>-site-<id>`
used to be followed by `docker rm -f <owner>-site-<id>`, which could remove a foreign container that merely held that name.
Now each add gets a random 128-bit `pages.request` label and an exclusive `--cidfile`. A failed start removes at most the id
Docker wrote to that cidfile, and only after `docker inspect` shows both `pages.owner=<this provider>` and this request's
`pages.request` token (`_remove_if_created`). A name collision with any other container is a 409 that changes nothing. Removal
of published sites, remove-by-name and the log use the full id of a container that carries this provider's owner label and
all four site labels; look-alikes (wrong or missing labels, another owner) are invisible to every operation.

**One daemon, no ambient context.** `docker_host` is required configuration (`unix:///<socket>`, `npipe:////./pipe/<name>`
or `tcp://127.0.0.1:<port>`) and is passed as `docker --host`. `DOCKER_HOST`, `DOCKER_CONTEXT`, `DOCKER_CONFIG`, TLS and API
version variables are removed from the child's environment and an empty private config directory is used. `docker run` uses
`--pull never`: the pinned image must already be local; nothing is fetched. Ports stay `127.0.0.1:<allowed port>:80`.

**Roots are trusted, operator-controlled configuration.** Enforced at start (POSIX): each root is at least two components
below the disk root, has no comma, quote or control character, does not overlap the provider's state directory (which is mode
0700), is owned by the provider's user or root and is not group- or other-writable, and every ancestor is owned by that user
or root and is not group- or other-writable unless sticky (such as `/tmp`). Symlinked roots are judged by where they lead.
Not enforced on Windows (the provider and tests ran there only as a development host). On WSL a root under `/mnt/<drive>`
is refused because drvfs reports mode 0777.

Exactly what this does and does not give: the folder is resolved with `realpath`, checked to lie inside a root, then the
resolved path is given to Docker, which resolves it again at mount time (the provider re-checks `realpath(folder) == folder`
immediately before `docker run`). The constraints narrow who can change an approved path to the provider's user and root. They
do **not** protect against an operator, that user, root, or any process that can write inside an approved root, who can swap a
folder for a symlink between the check and the mount or edit published content; and a symlink the operator places inside an
approved folder is the operator's decision. The mount is read-only for the container, not for the host.

Tests: 37 in `test_provider.py` (WSL, real Docker, disposable owner-labelled containers only), including the collision
controls (a foreign container with no labels, with another owner's labels, and with our owner label but no site labels, each
left untouched and the add refused 409), the port-conflict cleanup, `_remove_if_created` refusing every wrong owner, token or
id shape, the argument audit (`--pull never`, `--cidfile`, loopback publish, id-only removal), the pinned daemon against hostile
`DOCKER_HOST`/`DOCKER_CONTEXT`, and the root checks. The harnesses discover the daemon once with `docker context inspect`
(or `PAGES_TEST_DOCKER_HOST`) and pin it; they remove only containers carrying their own run's owner label.

## Launcher manifest in the sealed archive

`sealed/neocloud.json` is the app's only carried configuration: `app`, `name`, `version`, `description` and
`"resource_allowlist": ["kv://apps/registry"]`, with no `apis` and no bindings, so the node's grant list is unchanged (the
modules still come from the sealed label). `pages-hyper.patch` registers Pages on the desktop (`pages` -> `/apps/pages/index.html`)
and serves that static page, keeping the JSON `/`.

Harness contract (`hyper_pages.py`): `build` copies `.luaurc`, `loom.config.luau` and `neocloud.json` from `sealed/` only after
each matches its SHA-256 in `pins.json` (`sealed.files`); step 1 requires the archive to hold exactly the pinned file list
(`sealed.archive_files`: `.luaurc`, `loom.config.luau`, `main.luau`, `native/hyper.so`, `neocloud.json`, `ntar.json`), the
carried `neocloud.json` to equal `sealed/neocloud.json` byte for byte (and the pin), and its parsed form to allowlist exactly
`kv://apps/registry` with no `apis` or `bindings`. The revoke step now waits for the settled 403 and has the operator remove
anything an interim answer (201 from the old pool, or a 503 when a slow daemon outlasts the app's 8 s call) left running.
`ruff 0.17.6 check --select F` is clean on this folder (run with `PYTHONPATH=%TEMP%/ruff-0176`).

## Acceptance notes (defensive closeout)

- **Health probe refuses redirects.** The provider's probe of `127.0.0.1:<site port>` uses an opener whose redirect handler
  returns no new request, so a 3xx is only a status (the site is not serving its index) and its `Location` is never fetched
  (`provider.NoRedirect`). Test `HealthClient`: a test-owned loopback server answers 302 to a second test-owned loopback
  server; the probe reports 302 and the second server sees no request. The harness clients use the same no-redirect opener.
- **Docker inventories fail visibly.** Test and harness helpers (`inventory`, `container_exists`, `remove_ids`) raise on a
  non-zero `docker` exit; an unreachable daemon is never read as an empty inventory, and "absent" means Docker said
  "no such object". Cleanup lists only containers carrying the run's own `pages.owner` label and removes them by full id;
  test-created foreign look-alikes are removed by the id returned at creation. The read-only mount check requires Docker's
  "Read-only file system" error, not merely a non-zero exit.
- **Shell.** `run.sh pages|hyper <name>` runs the check through `tee` with `set -o pipefail` and returns the check's own
  status (`PIPESTATUS[0]`); a missing binary gives a non-zero exit.
- **Hyper pin.** `pins.json` pins `hyper.asset` and `hyper.sha256` = `1bb54da5e7732fcd7923b17d533c26acd584360c941a377031ef414850f6811d`.
  `hyper_pages.py` refuses a `--release-sha`, an asset name or release bytes that differ from the pin (before opening the
  archive); `--release-sha` is optional and defaults to the pin.
- **Lint.** Ruff 0.17.6 was first unavailable offline; `--select F` was approximated with an AST check
  (unused imports, f-strings without placeholders, unused locals) that found and fixed `hashlib` (provider.py), `threading`
  (pages.py) and `io` (hyper_pages.py). The real Ruff 0.17.6 was run afterwards and is clean.

## The provider's surface

Five operations, all on `127.0.0.1`, all needing `Authorization: Bearer <token>` (401 before routing, so an unknown path
also answers 401): `GET /v1/health`, `GET|POST /v1/sites`, `DELETE /v1/sites/<id>`, `GET /v1/sites/<id>/log`.

- No endpoint takes an image, command, mount, flag, environment, network or host path. A body with any field beyond
  `name`, `folder`, `port`, `hostnames` is refused (422, tested for `image`, `command`, `mount`, `args`, `bind`, `env`).
- Folders: `os.path.realpath` first, then "is inside one configured root" (so `..`, a sibling named like the root and a
  symlink out of it are all refused, and a non-existent path outside the roots does not reveal whether it exists). Commas,
  quotes and control characters in a path are refused because the path becomes part of a `--mount` value.
- Ports: only from the configured set, published on `127.0.0.1`; another site's port is 409; a port another process holds
  is 409 with nothing left behind.
- The image comes from configuration (`nginx:<tag>` or `nginx@sha256:...`), never from a request. The tests and the check
  pin `nginx@sha256:65645c7b...` (official `nginx:1.27-alpine`, amd64, image id `6769dc3a703c`).
- Containers: label `pages.owner=<owner>`, name `<owner>-site-<id>`. The provider lists, inspects, removes and reads the
  log of those only; a look-alike container without the label is invisible and is never removed (tested).
- Hardening per site: all capabilities dropped except `CHOWN SETUID SETGID NET_BIND_SERVICE` (nginx's master needs them),
  `no-new-privileges`, 64 MiB, 64 pids, `--restart no`, tmpfs for nginx's scratch directories.
- The token comes from the environment (`PAGES_PROVIDER_TOKEN`, at least 32 characters), never a file or argument, and is
  compared in constant time. There is no access log.
- Docker is run with an argument list, never a shell, and only with six fixed subcommands (`version`, `ps`, `inspect`,
  `run`, `rm`, `logs`).

## How the app reaches it (the closest existing NeoCloud mechanism)

NeoCloud's sandbox has no filesystem, process, socket or Docker module, and native modules and operator-defined host
capabilities do not exist yet (README, "Native modules": *Not yet*; NEOC-768). The one outbound path an app can be granted
is `@neoc/http`. So the interface is:

```
agent --Bearer--> /apps/pages/api/sites  --@neoc/http, loopback, Bearer--> provider.py --docker--> nginx container
```

Operator configuration is the platform's own: `neocloud secret set pages <NAME>` (value on stdin), the same pathway the
access slice uses, and `--grant-declared` at deploy:

| Name | Meaning | Unset |
| --- | --- | --- |
| `PAGES_AGENT_TOKEN_SHA256` | SHA-256 of the bearer an agent must send | every `/api/sites` route 503 |
| `PAGES_PROVIDER_URL` | `http://127.0.0.1:<port>` of the provider; the app refuses any other host | list 200 with the problem; add/remove 503 |
| `PAGES_PROVIDER_TOKEN` | the provider's bearer | as above |

The patched app's grants: `neocloud:http`, `neocloud:env`, `@neoc/http`, `@neoc/json`, `@neoc/hash`, `@neoc/hex`,
`@neoc/hmac`, `@neoc/tracing`. The check revokes `@neoc/http` and shows the app can then publish nothing (the revision
fails to load, 502), then restores it.

## Commands

```sh
# provider: tests against real Docker (Linux or Windows host with `docker`)
python3 -W error::ResourceWarning -I test_provider.py

# provider as the operator runs it
PAGES_PROVIDER_TOKEN=<32+ chars> python3 -I provider.py serve --config provider.json
#   {"roots": ["/srv/sites"], "ports": ["18300-18399"], "image": "nginx@sha256:...", "owner": "pages",
#    "state_dir": "/var/lib/pages-provider", "docker_host": "unix:///var/run/docker.sock"}

# app: build and the whole check (fresh node, Postgres, provider, deploy, operations)
python3 -I pages.py check --scratch /tmp/a7-pages-$(date +%s) --cache <upstream-files> --binary <neocloud> --port 18158 --report report.json
```

`--cache` is a directory holding `app/main.luau` and `app/neocloud.json` at the pinned commit; without it they are fetched
from raw.githubusercontent.com at that commit. Both are verified against the pins either way.

## Deliberate deviations from the Pages requirements (Alpha slice)

1. **One container per site, not one shared server** (decision 002 rebuilds a single server on every change). Per-site
   containers need no generated nginx configuration and a change to one site no longer interrupts the others (the open
   question in the index). The consequence is that decision 002's "no site on means no server" holds trivially.
2. **No hostnames, so no shared port** (decisions 003, 004, story 011): needs the single server's name-based virtual hosts.
   `hostnames` is refused with a plain sentence; a site needs a port.
3. **No site is kept while Docker is unreachable** (decision 012): the containers' labels are the only store. `add` is 503
   then; `list` is 200 with the problem and no sites.
4. **No enable/disable, edit, shared port, Docker choice** (stories 005, 006, 008, 011, 012, 013 are window operations; the
   agent contract is list/add/remove only, decision 001). The provider has `log`, which the app does not expose.
5. **The window/UI is not built** (Beta).

## What this proves, and what it does not

Proven here: a real nginx container, bind-mounted read-only on a loopback port, serves a fixture's actual bytes; health and
removal work; the folder is never modified; the provider refuses arbitrary paths, ports, images and flags; the ported
app drives all of it through the real NeoCloud route with access denied by default.

Not proven, and needing the platform owner (reported to the coordinator):

- **The binding is a convention, not a platform boundary.** `@neoc/http` is unrestricted egress ("any host"; the README
  lists an egress policy under *Not yet*). The loopback restriction is app code; a deployed app granted `@neoc/http` could
  call any loopback service it has a credential for. The provider's scope is real, but the node does not enforce that
  *this* app may only reach *this* provider. The missing server integration is: an operator-registered provider kind (or
  per-app egress allowlist) that grants one named capability instead of `@neoc/http`.
- **No server-side registration of the provider** (no `neocloud provider add`, no console page, no grant row for "pages
  provider"): the operator sets three secrets by hand.
- **The provider runs as a separate operator-run process**, not under the node's supervision, and is not started by the
  check's deploy: the check starts it. Windows: the provider and its tests ran on Windows; the full `pages.py check` ran
  on WSL (the node binary and Postgres are Linux). Docker Desktop reserves some host ports (WinNAT); the harness uses
  18300-18399.
- **Roots and images are trusted configuration** (see "Hardening after independent review"): an operator, the provider's user or root who can write inside an approved root can swap a path between the check and the mount or edit published content; that is not defended.
- The provider is Python, run next to the node; it had one independent review (cleanup finding fixed above), not a full audit.

Therefore the Pages app is **not** claimed as a passing A7 app. The Alpha capability (publish an approved folder read-only
through managed Docker, health, remove) is implemented and tested; the integration is the operator-managed interface above
and its platform enforcement is open.
