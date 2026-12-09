# Running Lute code on neoc

neoc runs Lute's own standard library and `@lute/*` modules, so a Lute project's scripts run unchanged. Grant the native modules a script loads (`--allow @lute/fs,...`; see [script permissions](../permissions/neoc.md)).

## What differs from Lute v1.0.0

Two public members are absent on neoc. Every other member of the 12 `@lute/*` modules has the same name and type on both runtimes (measured, [journal](log/2026-12-08-paired-suites-and-public-surface.md)).

| Member | On Lute | On neoc | Test it with |
| --- | --- | --- | --- |
| `@lute/system`'s `cpus` | a function returning one `{ model, speed, times }` per logical processor | `nil` | `print(require("@lute/system").cpus)` prints `nil` |
| `@lute/luau`'s `typeofModule` | a function | `nil`; needs Luau's type checker ([decision 032](../../crates/neoc/requirements/decisions/032-no-luau-type-checker-for-now.md)) | the three `LuauTypeofModuleSuite` cases |

Guard a call you cannot do without: `local cpus = system.cpus and system.cpus() or {}`; use `system.threadCount()` for the processor count, which both runtimes have.

## Checking it yourself

Lute's `tests/std` and `tests/batteries` suites (22 files, 993 cases) run on both runtimes with one command from the neoc repository, after `cargo build -p neoc`:

```sh
scripts/lute.sh run scripts/lute-paired.luau
```

It reports each file's cases on each runtime, names the three expected neoc failures (never counting them as passes) and exits 1 on a missing file, a skipped or lost case, differing case totals, an unexpected failure or a public member that differs without a recorded reason. On a host that refuses symlinks (a Windows account without the permission) `FsSuite.linkAndSymlinkAndCopy` fails on both runtimes and the command fails with it.
