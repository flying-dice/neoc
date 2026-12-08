# neoc-vm-lute-system: `@lute/system`

Lute's `@lute/system` module for neoc: facts about the machine the script runs on, as a read-only table: the thread
count, the host name, the temporary folder, total and free memory, the uptime, the operating system and the machine
architecture. A script loads it with `require("@lute/system")` once it is granted (`neoc run --allow @lute/system`,
`NEOC_ALLOW`, `neoc.json` or `-A`). The grant trusts the script to read all of it
([decision 031](../../neoc/requirements/decisions/031-a-grant-trusts-everything-the-module-can-do.md)).

## The reference

Lute v1.0.0, pinned as the submodule `crates/neoc-vm-lute/lute`:

- `definitions/system.luau`: the API and its types (`threadCount`, `hostName`, `tmpdir`, `totalMemory`, `freeMemory`,
  `uptime`, `cpus`, `os`, `arch`). Its words differ from what the code does for `os`, `arch` and the memory counts;
  the code wins, and neoc follows it
  ([`.issues/lute/the-system-definitions-do-not-describe-the-values.md`](../../../.issues/lute/the-system-definitions-do-not-describe-the-values.md)).
- `lute/system/src/system.cpp`: the behaviour. Every value is what libuv 1.50 reads: `os` and `arch` are `uv_os_uname`'s
  (`Darwin` and `arm64`, `Linux` and `x86_64`), the memory counts are MiB, `uptime` is `uv_uptime` (whole seconds on
  macOS, `/proc/uptime`'s fraction on Linux), `tmpdir` is `uv_os_tmpdir`, `threadCount` is `uv_available_parallelism`
  (on Linux lowered to a cgroup's CPU quota scaled by its weight), and a failed call is raised in libuv's words
  (`failed to get hostname: operation not permitted`, `libuv error: operation not permitted`).

Where neoc differs from Lute, the source says so beside the code and story 030 records it
(`crates/neoc/requirements/stories/030-run-my-lute-project-unchanged.md`):

- `cpus` is absent. Lute reads the per-processor times from a Mach call on macOS that no safe Rust API offers, and the
  workspace forbids unsafe code.
- `tmpdir` reads the program's own environment, which `@lute/process`'s `env` writes do not reach (Rust's `setenv` is
  `unsafe`), so a `TMPDIR` a script sets with `process.env` is not the folder `tmpdir` gives.
- On macOS `freeMemory` reads the page counts `host_statistics` reads through `sysctl` (`vm.page_free_count`,
  `vm.page_speculative_count`), and is 0 if they cannot be read.

## Layout

| Path | What |
| --- | --- |
| `src/lib.rs` | the module table and each value |
| `src/uv.rs` | libuv's text for the system errors a call can meet |
| `src/*_tests.rs` | unit tests, one file beside each source file |
| `features/*.feature` | the module's capabilities as user stories, run against the built `neoc` |

## Tests

The features are the black-box specification: each is a story in the user's words, and each scenario runs a Luau
script through the built `neoc` binary, granted as a user grants it, and checks what it printed and its exit status.
They run in `neoc`'s cucumber suite (`crates/neoc/tests/features.rs`), which finds the `features/` folder of every
runtime crate. The unit tests cover the variants the stories leave out, and the failures only the system can cause,
through seams that stand in for it (a `gethostname` that fails, a `kern.boottime` that is refused, a made-up
`/sys/fs/cgroup`).

`@macos` scenarios run neoc under `sandbox-exec` with a profile that refuses one `sysctl` read, to see the failures
Lute raises. `@linux @needs-docker` scenarios run neoc and Lute side by side in Lute's image, under conditions only a
container sets up from outside: a CPU quota, a pinned CPU set, a seccomp filter that refuses `uname` or
`sched_getaffinity`, an empty `/proc/uptime`, no `TMPDIR`.

```sh
# the unit tests
cargo test -p neoc-vm-lute-system --lib

# this crate's features alone, against the neoc cargo builds (an absolute --input replaces the folders the runner finds)
cargo test -p neoc --test features -- --input "$PWD/crates/neoc-vm-lute-native/system/features/*.feature"

# both coverage gates for this crate (white box: the unit tests; black box: the instrumented neoc driven by these
# features alone), each 100% of the lines of src/ less those marked `coverage-excluded` (both gates) or
# `coverage-unit-only` (the black box: what only a unit test can cause; `except linux`: counted on Linux, where a
# container reaches it); the markers are listed and counted at the end
scripts/lute.sh run scripts/lute-coverage.luau target/coverage-system both neoc-vm-lute-system
```
