# neoc-vm-lute-time: `@lute/time`

Lute's `@lute/time` module for neoc: a monotonic clock (`now`, `since`) and spans of time (`duration`), whose `Duration`
and `Instant` values have arithmetic and comparison operators. A script loads it with `require("@lute/time")` once it
is granted (`neoc run --allow @lute/time`, `NEOC_ALLOW`, `neoc.json` or `-A`). The grant trusts the script with what the
module can do, which is reading the clock
([decision 031](../../neoc/requirements/decisions/031-a-grant-trusts-everything-the-module-can-do.md)).

## The reference

Lute v1.0.0, pinned as the submodule `crates/neoc-vm-lute/lute`:

- `definitions/time.luau`: the API and its types (`now`, `since`, `duration.create`, `nanoseconds`, `microseconds`,
  `milliseconds`, `seconds`, `minutes`, `hours`, `days`, `weeks`, `Instant:elapsed`, the `Duration` readings and
  operators).
- `lute/time/src/time.cpp`: the behaviour, which wins where it differs from the definitions (error messages, the
  single-precision `since`, `toDays` and `toWeeks` as whole numbers, `-`, `*` and `/` raised to zero).

Where Lute has a bug, neoc keeps Lute's answer and logs it in `.issues/lute/` (`duration-subtraction-clamps-each-part-on-its-own`,
`duration-microseconds-of-a-second-is-not-carried`). Where neoc differs, the source says so beside the code and story 030
records it (`crates/neoc/requirements/stories/030-run-my-lute-project-unchanged.md`): `duration.create` and `nanoseconds`
take a whole 64-bit count where Lute's `luaL_checkinteger` is 32-bit
(`duration-create-and-nanoseconds-take-a-32-bit-integer`), and `getmetatable` of a duration or an instant answers `false`
where Lute answers `The metatable is locked` (mlua refuses a script-visible `__metatable` on a userdata).

## Layout

| Path | What |
| --- | --- |
| `src/lib.rs` | the module table, `Duration` and `Instant`, the clock, and what `@lute/fs` and `@lute/task` take of a `Duration` |
| `src/lib_tests.rs` | unit tests: the arithmetic of a timespec and every constructor, reading, operator and refusal |
| `features/*.feature` | the module's capabilities as user stories, run against the built `neoc` |

The clock is `uv_clock_gettime(UV_CLOCK_MONOTONIC)`, read through `rustix` on Unix; elsewhere it is the time since the
process first asked, the nearest the standard library gives.

## Tests

The features are the black-box specification: each is a story in the user's words, and each scenario runs a Luau script
through the built `neoc` binary, granted as a user grants it, and checks what it printed. They run in `neoc`'s cucumber
suite (`crates/neoc/tests/features.rs`), which finds the `features/` folder of every runtime crate. The clock gives no
two instants of known values, so a scenario about instants checks what must hold of them (order, sign, type), and the
unit tests give the exact values through instants they make themselves. The module has no answer of its own to a platform:
Lute prints the same on macOS and in its Linux image, so no scenario needs a container.

```sh
# the unit tests
cargo test -p neoc-vm-lute-time --lib

# this crate's features alone, against the neoc cargo builds (an absolute --input replaces the folders the runner finds)
cargo test -p neoc --test features -- --input "$PWD/crates/neoc-vm-lute-native/time/features/*.feature"

# both coverage gates for this crate (white box: the unit tests; black box: the instrumented neoc driven by these
# features alone), each 100% of the lines of src/
scripts/lute.sh run scripts/lute-coverage.luau target/coverage-time both neoc-vm-lute-time
```
