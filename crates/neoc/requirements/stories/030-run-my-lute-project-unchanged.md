---
type: story
importance: "Must have"
---

# Run my Lute project on neoc unchanged

As a Lute user, I want to run my project's scripts with neoc without changing their source, so that I can switch runtimes and keep my code.

## The goal

**25 of Lute's own 26 test files, at the pinned release (v1.0.0, `crates/neoc-vm-lute/lute/tests`), pass on neoc, and the 26th, `std/luau`, passes every case but the three that need Luau's type checker** ([decision 032](../decisions/032-no-luau-type-checker-for-now.md)).

That is the one measure. Every step below turns more of those files green, and the scoreboard says how far we are.

## Acceptance criteria

- One command runs each of the 26 test files on neoc, from the Lute checkout, and prints which pass and which fail, with the count.
- 25 pass, and `std/luau` fails only its `LuauTypeofModuleSuite` cases ([decision 032](../decisions/032-no-luau-type-checker-for-now.md)).
- A script that requires only `@std`, `@batteries`, `@lute` and its own files gives the same output and exit status under `neoc run` as under `lute run`.
- Performance, against Lute v1.0.0 on the same machine in paired trials (`crates/neoc/benchmarks/lute/`, [decision 026](../decisions/026-lute-is-neocs-reference.md)): requiring a tree of 50 small modules by path, running an empty script, a `@lute/fs` write-then-read loop on 1 KiB files, `@lute/crypto` sha256 of 1 MiB, and `task` spawn/defer/delay each take at most 1.5x Lute's time, and warn above 1.1x.

**Status today:** 25 of 26 (the goal; `std/luau` fails only its `typeofModule` cases, decision 032). Run the scoreboard with `scripts/lute.sh run scripts/lute-tests.luau` (after `cargo build -p neoc`); `scripts/lute.sh run scripts/lute-tests.check.luau` checks the scoreboard itself against its fixtures (`scripts/lute-tests.fixtures`). Slice 1, [Lute's JSON library unchanged](031-use-lutes-json-library-unchanged.md), is done: `require` by path, the pinned library embedded, `newproxy` and `utf8` back.

## Plan

Each step is one slice, done when its test files pass and the scoreboard is updated here. Steps run in order unless marked independent; a step that turns up a product decision records it on this page when it hits it, not before.

| Step | What it builds | Test files it turns green | Done |
| --- | --- | --- | --- |
| 1 | **The scoreboard** (`scripts/lute-tests.luau`, first `scripts/lute-tests.ts`). A command that runs each test file on neoc the way `lute test` does (require the file, run the registered tests with `@std/test`'s runner and reporter) and prints the table. Record the baseline. | none (0/26 recorded) | [x] |
| 2 | **Native modules and `@lute/process`, enough for the runner.** The way neoc provides `@lute/*` (where the code lives, how a module is granted), and the parts of `@lute/process` the runner and reporter call (`exit` and what `@std/process` needs to load). | `tests/std/stringext`, `tests/std/tableext`, `tests/batteries/base64`, `cli`, `collections/deque`, `difftext`, `toml` (7) | [x] |
| 3 | **Luau's built-ins as Lute offers them.** Every global and library Lute's runtime gives a script (`os`, `debug`, `vector`, `integer`, `gcinfo`), read-only as in Lute; `getfenv`, `setfenv` and `collectgarbage` stay out because Lute removes them, and `coroutine.close` waits for step 8. | none directly; Lute's assertions and reporter work (they need `debug`) | [x] |
| 4 | **`@lute/system`, and `@std/path` on it.** Values as Lute's implementation gives them (`os` is `uname`'s system name). | `tests/std/path/path.posix`, `path.win32` (2) | [x] |
| 5 | **`@lute/fs`.** Files, folders, handles, links; errors raised as Lute raises them. `watch` waits for step 8 and file times for step 7. (The pinned Lute has no `readIntoBuffer`.) | `tests/std/json`, `tests/batteries/glob` (2) | [x] |
| 6 | **The rest of `@lute/process`, and `@lute/io`.** `run`, `system`, `onSignal`, `homedir`, `pid`, `execPath` (`cwd` came with step 4); reading and writing the standard streams. | `tests/std/process`, `tests/std/io`, `tests/std/test` (3; `std/test` needs `execPath`, `args` and `run`) | [x] |
| 7 | **`@lute/time`.** `Duration` and `Instant` with their operators. | `tests/std/time` (1) | [x] |
| 8 | **`task` ordering on tokio.** Real Luau threads from `spawn`, `defer` and `delay`; deferred threads interleave at yields; `spawn` runs inline; a run lasts until no work is left. | `tests/lute/task`, `tests/std/fs` (2; `std/fs` also needs `fs.watch` and step 7's durations) | [ ] |
| 9 | **`@lute/crypto`.** Digests, `secretbox` compatible with Lute's, `password`. Independent of steps 5 to 8. | `tests/lute/crypto` (1) | [ ] |
| 10 | **`@lute/net`.** The client, the server, WebSockets both ways, as callbacks. | `tests/lute/net`, `tests/std/net` (2) | [x] |
| 11 | **`@lute/vm`.** `vm.create`. | `tests/lute/vm` (1) | [x] |
| 12 | **`@lute/luau` and `@lute/syntax`.** `compile`, `load`, `resolveModule`, and Luau's parser as Lute's tree types describe it. | `tests/std/luau`, `tests/std/syntax/parser`, `printer`, `query`, `utils` (5) | [x] |
| 13 | **Running a script like `lute run` does**, found by comparing neoc with Lute's own image (feature 030): an uncaught error prints as Lute prints it (`<msg>`, `stacktrace:`, the frames) and not `runtime error:` / `stack traceback:`; a script run as `main.luau` is named `./main.luau` as Lute names it; `require("@batteries/...")` from a user script is "not a valid alias" as in Lute (Lute's own library keeps it). Also found against Lute's image (standards round 2): `@lute/net`'s connection-refused wording; `vm`'s forwarded call returns the arguments before the results (`2 3 5`) and its missing-module error text; `@lute/crypto` accepts a number where Lute uses its string form; `@lute/time`'s missing-argument and `got duration` wording; the unreadable-module error; neoc's own frames in tracebacks. | none directly; feature 030's "same output as `lute run`" scenarios compare the whole stderr | [ ] |
| 14 | **Performance within Lute's bound.** Parked: no performance work until it is picked up again. Against a release build of Lute v1.0.0, startup of an empty script is 2.1x Lute's and `@std/json` 2.0-2.4x (both fail the 1.5x bound; [reference](../../benchmarks/lute/results/2026-12-06-lute-reference.md)): neoc's larger binary and engine setup, and Luau compiled with its assertions on. Try Lute's compiler settings (optimisation 2), trimming start-up work, and re-measure everything after step 8 (file calls now yield through tokio's blocking pool, and `task` gets its workload). Native code generation was measured and not kept: Lute v1.0.0 never compiles natively, and it slowed neoc's start-up and require. | none; the performance criterion | [ ] |

7 (step 2) + 2 (4) + 2 (5) + 3 (6) + 1 (7) + 2 (8) + 1 (9) + 2 (10) + 1 (11) + 5 (12) = 26.

## Decisions made along the way

- **Benchmarks: Lute only (the user, 2026-12-07).** neoc's performance is measured against Lute alone: Lute's library and `@lute/*` modules on neoc against a release build of Lute. The OpenResty and Go operation matrix (`lute-pr/8-perf-openresty`) is not merged and the comparisons are removed for now; OpenResty stays NeoCloud's reference (decision 026).
- **Repository tooling is Luau (the user, 2026-12-07).** Tooling scripts are written in Luau, not bun or Python. They are bootstrapped on the pinned Lute, `scripts/lute.sh` (`scripts/lute.ps1` for Windows PowerShell), which fetches Lute v1.0.0's official release binary for the host, refuses it unless its SHA-256 matches the release's own digest pinned in the script, takes only the `lute` binary from the archive (unpacked into a fresh, empty folder) and caches it in `.tools/lute-1.0.0` (ignored; outside `target/`, which `cargo clean` and CI's Rust cache prune). They run on neoc too, unchanged, once neoc runs them identically; Lute stays the runner for any gate that judges neoc (the scoreboard and its self-check), so a broken neoc cannot pass itself. The scoreboard was the first port: `scripts/lute-tests.luau` prints what `lute-tests.ts` printed, line for line, on Lute's tests, `scripts/lute-tests.check.luau` keeps every check of `lute-tests.check.ts` over the same fixtures, and both print the same under `neoc run` as under Lute (feature 030 compares the scoreboard's two runs). CI runs them with the pinned Lute, cached by version, platform and `scripts/lute.sh`; the `@needs-lute` features run on Linux and macOS, not yet on Windows (`scripts/lute.ps1` and the scoreboard's Windows paths are not yet seen to work on a Windows host). What Lute v1.0.0 lacks, the scripts work around in the open: `process.run` returns no process id and cannot kill, so each run's driver carries a token in a trailing comment and a run past its timeout is signalled by command line (`pkill -f`, `Stop-Process` on Windows); there is no stderr writer, so the few stderr lines go through a child shell; a child's stdin is a pipe that stays open; `@std/json` writes object keys in table order, so `--json` is not key-ordered; and Lute exits 0 when the main thread raises an error after it has yielded (any file or process call yields), so each script runs under `xpcall` and exits 1 on an error itself (neoc exits 1 there: a difference from Lute, recorded here, not yet decided). Differences neoc showed running them, recorded as data: `neoc run <script> --flag` refuses the flag (clap: "unexpected argument") where `lute run <script> --flag` passes it to the script, so neoc needs `neoc run <script> -- --flag` or the `neoc <script> --flag` shorthand (a drop-in difference to fix in neoc's command line); neoc asks for grants (`--allow @lute/fs,@lute/process,@lute/system,@lute/task`), by design; `process.run` returns about half a second later than Lute's when a grandchild still holds the pipes after the child exits (Lute returns at the exit), with the same result.
- **Native `@lute/*` modules** live one crate per module in `crates/neoc-vm-lute-native/<module>` (`neoc-vm-lute-<module>`), in plain mlua because Lute's shapes do not fit mlua-ir's typing, and register through `neoc_vm_core::lute`, not mlua-ir, so they stay out of the `std:`/`lib:` schema and codegen. `neoc-vm` links them all. (Step 2.)
- **Grants:** a `@lute/<m>` module is asked of the engine's `RequirePolicy` under that name when it loads, so `--allow @lute/process`, `neoc.json`, the prompt and `-A` work as for any module. Lute's pure-Luau library and a script's own files need none. The scoreboard grants every `@lute/*` module through `NEOC_ALLOW` ([decision 030](../decisions/030-environment-variables-configure-the-allow-list.md)), so the neoc processes Lute's tests start inherit the grants. (Step 2.)
- **A module only offers what is built:** an unbuilt function is absent, never a stub. (Step 2.)
- **The scoreboard's own check:** `--root <dir>` points it at another tests folder, so `scripts/lute-tests.check.luau` can prove it tells a passing file from a failing one, names the first failing case, ends a run that outlives `--timeout` (SIGTERM, then SIGKILL after 2 s, given up on 2 s after that) and refuses bad usage with exit 2. Until step 3 brings `debug` back, `@std/test`'s assertions cannot record a failure on neoc (they call `debug.info`), so the failing fixture raises the record an assertion raises, and a real file whose failures go unrecorded reports how many failed. (Step 4.)
- **`@lute/system` values come from where libuv 1.50 reads them**, as Lute's C++ gives them: memory in MiB (Lute's code, not its `.luau` definitions), `uptime` with `/proc/uptime`'s fraction on Linux, `tmpdir` from `TMPDIR`/`TMP`/`TEMP`/`TEMPDIR` then `/tmp` with no trailing `/` and raw bytes kept, `freeMemory` on macOS as free plus speculative pages, `threadCount` as libuv computes it from cgroup quotas and weights, macOS `uptime` raising when the boot time cannot be read. `cpus` stays absent: Lute's per-processor times come from a Mach call on macOS that no safe Rust API offers, and the workspace forbids unsafe code. (Step 4.)
- **Built-ins are read-only in `neoc run`, not yet in NeoCloud apps.** `make_read_only` freezes the libraries and `_G` and gives the main state a writable global table that reads through, as Lute's `luaL_sandbox` does; a script's own globals may shadow built-ins, as in Lute. Luau's `safeenv` stays off, because with it a chunk keeps reading an old `package.path` after a script assigns it. NeoCloud apps gain the restored libraries but keep writable built-ins until NeoCloud opts in. (Step 3.)
- **Native `@lute/*` errors are plain strings**, as Lute raises them: what libuv refuses is the message alone, an argument error carries Luau's location prefix. One helper (`neoc_vm_core::lute::function`) does it for every module. (PR 2 review.)
- **Each module required by path has its own global table**, as Lute runs each module on its own sandboxed thread; modules found by name keep sharing the script's globals (Lua 5.1). Workers are read-only exactly when their parent is. (PR 2 review.)
- **`@lute/fs`'s `copy`** follows libuv: copying a file onto itself does nothing and succeeds. (PR 2 review.)
- **`@lute/fs` runs synchronously** inside the call: Lute yields during file work, so a script that opens a FIFO for reading while a task is meant to write it hangs on neoc (PR 2 review; fixed with step 8's scheduler), opens files with Lute's exact flag rules through `rustix` on Unix, and words errors as Lute and libuv do. (Step 5.)
- **`@lute/process` and `@lute/io` (step 6):** everything the pinned Lute has (`run`, `system`, `homedir`, `cwd`, `exit`, `execPath`, `env`, `args`; `pid` and `onSignal` are not in v1.0.0). `env` writes go to a record the module keeps, because Rust 2024's `setenv` is `unsafe`: reads, `run` and `system` see them, `std:env` and `std:process` do not. `run`, `system` and `io` wait inside the call until step 8. A child neoc gets its grants from the environment ([decision 030](../decisions/030-environment-variables-configure-the-allow-list.md)).
- **`@lute/time` (step 7):** all 23 functions with Lute's arithmetic quirks (subtraction clamps each part at zero, `toDays`/`toWeeks` truncate, elapsed time is single precision). Durations take 64-bit integers where Lute's `luaL_checkinteger` overflows at 32 bits; `getmetatable(d)` is `false` where Lute gives "The metatable is locked", because mlua locks userdata metatables with `false`.
- **Running like Lute (PR 3):** `neoc <file> a b` runs the file as `neoc run <file> -- a b`; chunks are named as Lute names them (`@<path>`, Lute's library `@@std/…`), so errors read `<path>:<line>:`; `@lute/process.args[1]` is the program (a script's path, `<eval>` for `-e`, a compiled executable's `argv[0]`). `NEOC_ALLOW` takes the names `--allow` takes; there is no variable for `-A`, so an allow-all never reaches child processes unseen.
- **One grant per module, honestly described ([decision 031](../decisions/031-a-grant-trusts-everything-the-module-can-do.md)):** `@lute/process`, which Lute's `@std/path` loads, trusts a script to run any program and read and write the environment, so it is effectively full trust; the guides say so. `neoc bogus` still exits 2: the `neoc <file>` shorthand applies only to an existing file or a `.luau`/`.lua` name. (PR 3 review.)
- **`@lute/vm` (step 11):** a child engine comes from neoc's worker factory, so it never has more grants than its parent and is read-only exactly when its parent is; when a child function raises, the call raises (Lute leaves the caller waiting forever).
- **`@lute/luau` (step 12):** one crate compiles Lute's own C++ (`luau.cpp` without `typeofModule`, its module resolvers) against the Luau mlua already builds, so the binary carries one Luau; the only unsafe code is one documented line in that crate. `luau.load` accepts only the value `luau.compile` returned in the same process ([decision 015](../decisions/015-never-run-luau-bytecode.md) holds); `resolveModule` reports paths on the real file system, as Lute does, and loads nothing. v1.0.0 has no separate `@lute/syntax`: the tree lives in `@lute/luau`.
- **`task` on tokio (PR 4):** one queue of ready threads in front of tokio; `spawn` runs inline, `defer` interleaves at yields, a run drains; every async host call goes through one wrapper the scheduler can drop, so cancelling a task or closing its coroutine releases its wait at once (a `process.run` child dies); timers are the scheduler's own ordered queue; `coroutine.close` is back. Ctrl-C/SIGTERM end a run with 130/143, on their own thread so a loop that never yields still ends; a script waiting on `on_shutdown` cleans up first, a second signal exits at once (story 024, open question 21 settled). `require` may yield while a module initialises (Lute v1.0.0 refuses: temporary, until the scoreboard's driver loads test files through `loadModule`), with one shared, abandonable load per module.
- **Follow-up fix slice from PR 4's last review (not blocking):** stdin chunks to the oldest live reader; two false require-cycle reports (settled modules, a raised wait); a closed `std:task` whose deferred resume was queued first never completes; closing thousands of delayed threads scans every timer (quadratic); the signal thread's runtime should be built inside it. Also: the `neoc-vm-lute-fs` test `closing_a_handle_another_thread_reads_lets_the_others_run` is timing-dependent (its own script races; failed once under parallel load, passed on every rerun): release its read from the test, as M3's stream tests now do. And: `scripts/lute-coverage.sh` now fails honestly while the scoped crates miss lines (white gate: `@lute/io` 56%, the net server 85%, others below 100%); close them with scenarios or remove dead code.
- **`@lute/net` (step 10):** client (curl's defaults, the platform's trust store), server (hyper and tungstenite, Lute's defaults and `reuseport`), WebSockets both ways, events as callbacks on their own threads; an upgrade handler that waits answers `500 upgrade handler cannot yield`, as Lute does. Server TLS is refused with a clear error (backlog: no Lute test needs it). Differences: response header names are lower case and come from the last response of a redirect chain; several `set-cookie` headers are joined with a line feed; error wording is neoc's HTTP layer's after Lute's prefixes.
- **PR 6 review outcome:** `luau.load` refuses a non-table environment (it could crash neoc); resolver config files run under a 2 s deadline (no memory limit yet: a known risk); `const` survives a parse round trip; four bugs in Lute's own C++ fixed and marked `neoc:` (a `[[...]]` string type crashed the VM). `@lute/net`'s client follows curl (WebSocket close frames sent within a 5 s deadline, `onopen` first, subprotocol offers, curl's redirect rules, `http://` proxies from the environment with credentials never in errors or request lines); the server refuses request bodies over 64 MiB with 413. Differences: only `http://` proxies; a cross-origin redirect drops a few more headers than curl; a subprotocol offer fails if the server answers none.
- **Known differences from Lute:** a path cannot climb above the folder neoc runs in, so an `init.luau` at that root stays module `init` and its `./` stays inside; `exit` also ends processes the script started, as every neoc exit does (steps 1 and 2); Windows `uptime` is whole seconds, where libuv keeps the fraction (step 4).
- **`@lute/*` in NeoCloud:** an app is offered a `@lute/<m>` module only if it is granted, and none is offered to apps today (PR 1 review). Path requires do not work in NeoCloud apps yet: its yielding `require` makes mlua's navigator fail with "require is not supported in this context" (backlog).
- **Not yet compiled on Linux:** the Linux-only code of `threadCount` (cgroup quotas, affinity) and `uptime`. The work stays local, so no CI runs it; check it once Docker or a Linux cross-toolchain is available.

## Performance (local evidence, 2026-12-06)

**The reference is a release build of Lute v1.0.0**, not the published arm64 binary: Lute's arm64 release job configures its build directory twice and loses `Release`, so `ghcr.io/luau-lang/lute:bin-1.0.0` on arm64 runs unoptimised and plain Luau 4-5x slower than v1.0.0 built as Lute intends (`crates/neoc/benchmarks/lute/results/2026-12-06-lute-reference.md`; logged in [.issues/lute](../../../../.issues/lute/the-arm64-release-binary-is-unoptimised.md)). Decision 026's "Lute, pinned at one release" holds; the harness builds the pinned tag as a release.

Paired, Docker on Apple silicon, aarch64; ratio is neoc's time over release Lute's.

| Workload | Ratio | Verdict |
| --- | ---: | --- |
| `@std/json` deserialize 4 KB / 512 KB | 2.2 / 2.0-2.4 | **fail** |
| `@std/json` serialize 4 KB / 512 KB | 2.1-2.2 | **fail** |
| require a tree of 50 modules | 0.62 | pass |
| empty script start-up | 2.1 | **fail** |
| `@lute/fs` 1 KiB write and read | 0.04 | pass (before step 8's yielding calls) |
| `@lute/crypto` sha256 1 MiB | 1.04-1.08 | pass |
| `task` scheduling | | not yet measured |

Plain Luau runs 1.2-1.9x slower on neoc. Lead: neoc's Luau is compiled with its assertions on (no `NDEBUG`); turning them off gained 15-30%. Step 14, parked, is where it will be acted on. neoc is benchmarked against Lute only: Lute's library (`@std`, `@batteries`) and the `@lute/*` modules on neoc against the same on a release build of Lute (the user, 2026-12-07; the OpenResty and Go comparisons are removed for now).

## Scoreboard

| Date | Passing | Note |
| --- | ---: | --- |
| 2026-12-06 | 0 / 26 | scoreboard in place; every file stops at the first native module, `@lute/process` |
| 2026-12-06 | 7 / 26 | step 2: `@self` and `./` from `init` modules, native `@lute/*` modules, `@lute/process.exit`, `@lute/system.os`/`arch`; `path.posix` runs 75 of 77 cases (the rest need `process.cwd`) |
| 2026-12-06 | 9 / 26 | step 4: `@lute/system` (all but `cpus`), `@lute/process.cwd`; `path.posix` and `path.win32` pass; the scoreboard ends hung runs, names the first failing case and has its own check |
| 2026-12-06 | 11 / 26 | PR 2: step 3 (built-ins, read-only in `neoc run`) and step 5 (`@lute/fs`); `std/json` and `batteries/glob` pass; `std/process` now names its failing cases |
| 2026-12-06 | 13 / 26 | PR 3 so far: step 6 (`@lute/process`, `@lute/io`) and step 7 (`@lute/time`); `std/process` and `std/time` pass; `std/io` and `std/test` wait for decision 030's environment allow list, `neoc <file>` and Lute's chunk names |
| 2026-12-06 | 15 / 26 | PR 3: `NEOC_ALLOW` (decision 030), `neoc <file>`, Lute's chunk names, `process.args`; `std/io` and `std/test` pass |
| 2026-12-07 | 25 / 26 | PR 6: steps 10 (`@lute/net`), 11 (`@lute/vm`), 12 (`@lute/luau`), on PR 4's scheduler; the goal (decision 032) |

## Module alignment track

Bringing module authoring into line with the pivot (decisions 033-036), so existing modules can be aligned after v0.3.0. The process analysis is [design 008](../designs/008-module-authoring-process.md); the repositories each have a `lute` branch.

| Slice | What | Where | Done |
| --- | --- | --- | --- |
| M1 | The module authoring process written for authors: names, aliases, grants, errors, `buffer`, definitions, gates, change process | `neoc-module-dev-skill` `lute` (01e4889) | [x] |
| M2 | mlua-ir: `@neoc/<m>` names give valid type names; `buffer` both ways; async functions and methods built by the host (a script shadowing `coroutine` cannot break them), a `Stream`'s `next` and `items` included (a pending `next` holds the stream and none of its other arguments) | `mlua-ir` `lute` (68e9248, 22c03a3, f54e066) | [x] |
| M3 | neoc takes mlua-ir's `lute` and adds a feature for a script that shadows `coroutine` (story 001 criterion 7: `std:task`, `@lute/task`, `@lute/vm` and a `lib:csv` stream keep working). mlua-ir is consumed as a pushed git rev of its `lute` branch (f54e066), pinned in the root `Cargo.toml` and `crates/neoc-module/Cargo.toml`; `Host::async_function` makes every mlua-ir async function and method, a stream's `next` and `items` included, through `lifecycle::async_function`, as neoc's own and the `@lute/*` modules' are, so a stream read in a coroutine the script resumes yields to it and finishes, and a task cancelled in a read lets go of it in the scheduler's next turn | neoc | [x] |
| M4 | mlua-ir: Luau-worded argument errors as strings, raised error tables, the one-`.luau`-per-module definitions generator (decision 035) | `mlua-ir` `lute` | [ ] |
| M5 | Rename the 45 `std:`/`lib:` modules to `@neoc/*` (decision 029) | neoc | [ ] |
| M6 | Native modules load through Luau aliases (decision 033): how a library file is named and found where a `.luau` would resolve, how its entry point and ABI check work then, granted by library name; `neoc-module-spec`'s standard `require.feature` updated | neoc, `crates/neoc-module*` | [ ] |
| M7 | Module kit: a `lute` benchmark reference kind; `kit doctor` rejects reserved (`@neoc`, `@lute`, `@std`, `@batteries`) and `@`-prefixed grant names | neoc `tooling/module-kit` | [ ] |
| M8 | Merge `lute` into `develop`, cut v0.3.0; move the skill's pins, the template and the `neoc-vnd-*` repositories together (regenerate `neoc-vnd-serde-json` and `neoc-vnd-toml` from the template first) | all | [ ] |

## How the work is done

As local pull requests fanned out to workers, gated on Lute's own test files, the features, coverage and paired benchmarks, and reviewed by Codex and Claude together: the [lute-compat skill](../../../../.agents/skills/lute-compat/SKILL.md) is the process, so any agent can pick up the next step.

## Related

- [External issues](../../../../.issues/README.md): the internal log of defects and limits in Lute (`.issues/lute/`), Luau, mlua and others.
- Decision: [Be a drop-in replacement for Lute](../decisions/025-be-a-drop-in-replacement-for-lute.md)
- Decision: [Lute is neoc's reference](../decisions/026-lute-is-neocs-reference.md)
- Decision: [Run Lute's own Luau library unchanged](../decisions/028-run-lutes-own-luau-library-unchanged.md)
- Story: [Use Lute's JSON library unchanged](031-use-lutes-json-library-unchanged.md)
