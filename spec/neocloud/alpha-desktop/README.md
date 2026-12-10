# Alpha A7 whole-desktop gate

One fresh NeoCloud node, the desktop first, every planned app revision, then the same again from a second independent fresh
state ([plan](../../../plans/alpha-beta-rc1.md), A7 and the Alpha exit).

`gate.py` is **glue**. It does not replace any slice harness; it imports their builders and service probes by path and points
each slice's own node helper at the one node it starts (`adopt`): same URL, control token, data directory and environment, but
the slice never starts or stops a node of its own.

| Slice | Apps | What the gate reuses |
| --- | --- | --- |
| [a7-collection](../a7-collection) | apps (desktop), calculator, notes, notebooks, projects, todos, keychain, telemetry, a7-template-app | `build` (pins, patches), `CHECKS`, `check_assets`, the negative control |
| [a7-access](../a7-access) | agents, dns | `build`, `Run.check_agents`, `Run.check_dns` (configured test access and the refusal without it), the controls |
| [a7-host](../a7-host) | processes, services, terminal | `build`, the provider process, the refusal and service methods of `Run`, its `NATIVE` rows |
| [a6-skills](../a6-skills) | skills (+ `skills-sibling`) | `port.build`, `check_sealed`, deploy/grant/`create_skill`/`read_skill`/`withheld` |
| [a6-hyper](../a6-hyper) | hyper-probe (+ `hyper-sibling`) | `build.project`, the fixture, `check_real_get`, `sibling_denied` |
| [a7-pages](../a7-pages) | pages (+ `pages-sibling`) | `hyper_pages.build`, the 13 steps of `Run`, the provider process |
| [a7-containers-provider](../a7-containers-provider) | containers | `port.build`, `provider.py`; the service probe is written here (that slice has none yet) |

What the gate adds, over the whole set: the fresh-state check, the desktop-first check, the **exact launcher registry**
(every planned launcher, nothing else, each URL opens at its deployed revision), local assets served byte-identical, a node
restart on the same data with a read-back per app, a credential scan across everything, and the comparison of two instances.

## Run it (Linux or WSL)

```sh
NEOCLOUD_POSTGRES_DIR=/tmp/neoc-alpha-postgres LD_PRELOAD=/usr/lib/x86_64-linux-gnu/libstdc++.so.6 \
python3 -I gate.py run --root /tmp/neoc-alpha-alpha-desktop-$(date +%s) \
  --binary /tmp/neoc-alpha-coordinator-target/debug/neocloud --neoc /tmp/neoc-alpha-coordinator-target/debug/neoc --port 18177 \
  --hyper-release neoc-hyper-0.1.0-x86_64-unknown-linux-gnu.tar.gz --hyper-sha <sha256> \
  --pinned <public release assets> --instances 2 --report report.json
```

`run.sh <id>` does the above with this machine's caches and writes `stdout`, `stderr`, `report-<id>.json` and `status-<id>.txt`
under `F:/neoc-alpha/evidence/alpha-desktop`. Use `MSYS_NO_PATHCONV=1 wsl.exe -d Ubuntu -- bash -lc 'bash /mnt/f/.../run.sh <id>'`
from Git Bash. Nothing is read from an existing database or deployment copy: archives are rebuilt from public release assets
(verified against pinned SHA-256), the explicit patches, and the Hyper release whose SHA-256 is given on the command line.

## Rows and exit status

`pass`, `fail`, `error`, or `blocked` (a missing capability or an input that could not be built: never counted as a pass).
Exit 0: every planned row passed in every instance and the instances agree on archive digests, revisions, grants and
outcomes. Exit 1: a row failed or errored, or the instances differ. Exit 2: nothing failed but at least one row is blocked.
A port that another process holds is waited for (`--port-wait`) and then refused, never taken over.

The Windows service check selects an installed, stopped service from a short list by querying the Service Control Manager before granting the fixture access. It checks that service alongside EventLog and a missing name, and reads the same three names again after restart. If the host supplies no stopped control, the report records the operation as blocked.

## Limits that are the gate's own

- The credential scan covers what the node and the providers return and log, not the node's Postgres files.
- `hyper` and `@neoc/http` are unrestricted egress grants; the loopback rule is each app's own code (see the slice READMEs).
- Docker is touched only by the Pages provider (its own labelled nginx containers) and by the two labelled alpine fixture
  containers the Containers probe starts and removes by name.
