# A7 access slice: Agents and DNS

Builds Agents (`v0.1.0-preview.1`) and DNS (`v0.1.0-preview.1`) from their **pinned release assets**, applies a reviewable
patch that ports the legacy module names and the declared grants together, and checks both on a fresh loopback node
through their real HTTP APIs. `apps` (v1.11.1, as released) is deployed first so the launcher registry exists. The
collection slice lives in `../a7-collection` and is not touched.

- `pins.json`: repo, tag, source commit, asset SHA-256, deploy name and patch per app; the migration map; the
  negative controls (the unpatched releases).
- `patches/{agents,dns}.patch`: `lib:url|unicode|hash|hex|hmac` → `@neoc/*`, in `require` calls and in `neocloud.json`
  `apis` together. Nothing else changes (the APIs the apps call behave the same on the `@neoc` modules).
- `access.py`: Python standard library only; `build` is deterministic (same pins + patches → same archive digests).

```sh
python3 -I access.py check --scratch /tmp/neoc-alpha-a7-access-$(date +%s) --cache <pinned-downloads> \
    --binary /tmp/neoc-alpha-target/debug/neocloud --port 18157 --report report.json
```

## How access is configured (no revision change needed)

Both apps read `ADMIN_TOKEN_SHA256` (DNS also `AGENT_TOKEN_SHA256`) with `neocloud:env`: variables, then secrets. The
operator pathway is `neocloud secret set <app> <NAME>` (value on stdin); the check writes the SHA-256 of a random
64-hex **synthetic** bearer. A secret change hot-swaps the app's VM pool in the background (about 0.1 s here, recorded per secret in the report), so the
check polls until the old pool's 503 is gone and records the wait. Bearers live in memory and the child's stdin only and
and their stored digests are searched for (see Hygiene).

## What the check does

| Step | Expected |
| --- | --- |
| fresh: scratch dir new and named `neoc-alpha-a7-access-*`, port free, then `/api/apps` and `/api/projects` empty, no `/apps/*` route, `neocloud apps` empty. Nothing is deployed or configured if this fails | passes before any deploy or secret |
| deploy `apps`, `agents`, `dns` with `--grant-declared` | no pending grants; `@neoc/*` + `neocloud:{http,sql,env}` granted |
| control: deploy the unpatched releases | 400 naming the `lib:` grants |
| no access configured, data routes including the POSTs | 503 "waiting for the operator to configure access"; the board and list stay empty |
| access configured; no / wrong / malformed bearer, on GET and on the real POSTs (Agents `/api/agents`, DNS `/api/records` and `/api/agent/records`, reserved `*.example.test` names) | 401, and the stored state read back with the real bearer is identical before and after |
| DNS: admin bearer on the agent route and agent bearer on the board (GET and POST) | 401 all |
| Agents: authorized list; register a fixture endpoint; list it back | 200 `[]`; 201; 200 |
| Agents: credential field; `kind=container` | 422 (no credential service, no container runner) |
| DNS: create `a7-<tag>.example.test` → `192.0.2.53`; board; duplicate; invalid name | 201; listed; 409; 422 |
| DNS agent route: create `2001:db8::53`, read back | 201; 200 |
| launcher | registry is a list of `{key, value}` holding exactly `agents` and `dns`, with their URL, and each URL opens |
| hygiene | see below |

## Hygiene, exit status and provenance

- **Hygiene.** Each inspected response must itself be a success of the expected shape (app logs `200 {lines: [...]}`, registry
  `200` list of two, secret listings `200 {secrets: [...]}` with exactly the expected names: `apps` none, `agents`
  `ADMIN_TOKEN_SHA256`, `dns` `ADMIN_TOKEN_SHA256` and `AGENT_TOKEN_SHA256`). Then the three bearers, their three stored
  digests and the control token must be absent from `node.log`, the three apps' logs, the registry, the secret listings, every HTTP
  and CLI output of the run, and the report. **Not inspected: the node's Postgres files** (the digest is stored there as a
  secret), so the claim is about what the node returns and logs, not about storage. The scan is not mutation-tested.
- **Exit status.** `access.py check` exits 0 only when all 10 expected steps ran and passed with no raised error; a missing
  step, a reused scratch directory, a missing binary or a port already in use is non-zero. The evidence wrapper
  `evidence/a7-access/run.sh` propagates it (`set -o pipefail`, `PIPESTATUS`) and writes `status-<id>.txt`.
- **Provenance.** The report's `environment` records the binary's SHA-256, size and version, Python, zlib and `patch`
  versions, the kernel, the Postgres server directory and server version (read through the app SQL runner), the
  `LD_PRELOAD` override, and the SHA-256 of `access.py`, `pins.json` and both patches.

## Fixtures (owned, loopback only)

Two tripwires bound to `127.0.0.1` on ephemeral ports that record and answer nothing: a TCP listener as the remote
agent's ACP endpoint (registered as `ws://127.0.0.1:<port>/acp`) and a UDP socket as the DNS adapter (the DNS `port`
and `upstream` settings point at it). The report states how many connections or datagrams arrived. Nothing launches an
agent or workflow. Records use RFC 2606/5737/3849 documentation names and addresses.

## Direct limitations

- Neither app has an outbound provider call. Agents stores a registration and never connects (its `providers` all report
  `supported: false`); DNS keeps names in its own Postgres schema and has no resolver. The tripwires prove that nothing
  went out; they cannot show a provider working, because the pinned releases have no such path. Real ACP chat and a DNS
  service remain the operator-adapter work the apps themselves report (`readiness: partial`).
- "Create/read in the mock provider" is therefore create/read in the app's own store.
- Not covered here: restart on the same data directory, a second clean instance (Alpha exit), the desktop UI in a browser.
