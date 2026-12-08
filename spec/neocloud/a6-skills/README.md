# A6: Skills over `@neoc/yaml`

Alpha A6 ([plan](../../../plans/alpha-beta-rc1.md)): deploy the pinned Skills 0.1.0-rc.1 as a sealed `.app.ntar`, POST a skill,
read its YAML front matter back, restart, and show an app without the `@neoc/yaml` grant fails naming it. YAML is a `@neoc`
built-in battery: the app carries no native library, alias or vendored module (the vendored-library test is Hyper's).

| File | What it is |
|---|---|
| `patches/skills.patch` | The whole change to the release: five `require` lines in `main.luau` and the same five names in `neocloud.json` `apis`. |
| `port.py` | Verifies the pinned release, applies the patch, adds `loom.config.luau`; writes `port.json` (every file's SHA-256, the `expected_label` a faithful seal must carry). Reproducible. |
| `acceptance.py` | The HTTP acceptance. Input: a real `.app.ntar`, the project and `port.json`. |
| `test_acceptance.py` | 14 tests of the sealed-archive check (no node): `python3 -I test_acceptance.py`. |

## Port

```
python3 -I port.py build --out /tmp/neoc-alpha-a6-port-X --skills skills-0.1.0-rc.1.tar.gz   # SHA-256 48561b28…c147335
neoc build --project /tmp/neoc-alpha-a6-port-X/skills --target linux_x64 --out <DIST>
```

`neocloud:http|sql` -> `@neocloud/http|sql`, `lib:json|unicode` -> `@neoc/json|unicode`, `vnd:serde_yaml` -> `@neoc/yaml`.
Preserved byte for byte: the handler, SQL, routes, `public/`, the launcher registration, name/version/description and
`resource_allowlist` (`kv://apps/registry`). `loom.config.luau` is the only added file: runtime 0.3.0, entry `main.luau`,
`allow = { "@neoc/yaml" }` (the explicit built-in grant), target `linux_x64`.

## Accept

```
python3 -I acceptance.py --app <DIST>/skills-0.1.0-rc.1-linux_x64.app.ntar --project <OUT>/skills --port-json <OUT>/port.json \
    --apps-release apps-1.11.1.tar.gz --binary <neocloud> --scratch /tmp/neoc-alpha-a6-<unique> [--port 18147]
```

Fresh node on loopback, data under the new `--scratch`. Ten steps (see the script's header); the run passes only when all
pass and otherwise reports `blocked_at`. Step 1 requires a real seal: `.app.ntar` name, canonical entry order, label format/name/
version/target/runtime/abi/entry/allow/builtins equal to `expected_label`, `files` hashes equal to the ported tree and to every
member's bytes, no native library, `neocloud.json` carried with its `resource_allowlist`. Later steps compare the
`x-neocloud-revision` header on POST 201 and GET, before and after a restart, with the persisted active revision
(`/api/apps`), check the stored bundle against the tree, the desktop registry's launcher metadata, and that the sibling
without `@neoc/yaml` fails with a message naming it. The unsealed control is the same script given a plain `.tar.gz`: it stops at step 1.

## Result

The coordinator ran the real sealed proof on a fresh WSL node (port 18147, `/tmp/neoc-alpha-a6-skills-coordinator-*`,
neocloud 0.3.0) and all 10 steps passed. Evidence, outside the repository: `F:/neoc-alpha/evidence/a6-skills-coordinator.sh`
(command), `.stdout`, `.stderr` and `-report.json`.

| Recorded | Value |
|---|---|
| Port tree SHA-256 | `4c89dce17e0593f9a4e5f32971f9e80a115f05a7f4de2c6c1f7ed71bf50d3ae4` |
| `.app.ntar` SHA-256 (`skills-0.1.0-rc.1-linux_x64`) | `930f2ce5872365fb99f43157b3d5a56347d69cf3c3496b703b5e86f020beb63d` |
| Label (`ntar.json`) SHA-256 | `27ecd672515c546e8da442373e39ea9782206cc1d96b0132bfe9a7168b4b0d2c` |
| Served revision | `226d8c60b0b32ccf`, the same on POST 201 and GET, and as the persisted active revision, before and after the restart |
| Grants | `@neoc/json`, `@neoc/unicode`, `@neoc/yaml`, `neocloud:http`, `neocloud:sql` (the five pending after deploy, granted explicitly) |

What the run showed: the seal equals the ported tree (label and every file hash, `neocloud.json` and its
`resource_allowlist` carried, no native library); POST 201 with a unique description full of YAML-significant characters;
GET returned `SKILL.md` with YAML front matter and an equal `metadata.description`; the desktop registry lists Skills with
the pinned metadata and its URL opens; the sibling deployed from the same archive without `@neoc/yaml` failed with 502,
`@neoc/yaml isn't granted to skills-sibling`; after stop and start on the same data, with no redeploy, the revision, grants,
skills and launcher entry were unchanged and a second skill round-tripped.

This is a proof of the A6 acceptance on the node build the coordinator used. The dependency-hardening candidate will be
rerun through the same command before A6 is recorded against it; this result is not carried over to it.
