---
type: decision
status: proposed
---

# Functions that are hot get native code, made once for the process

Proposed, for review. It replaces the outcome of 6 December 2026, when native code was measured and not kept: mlua's `luau-jit` compiles every chunk as it loads, which made start-up 1.37 times and loading 50 modules 1.43 times as long.

**neoc compiles a function when it proves worth it**: at its 200th call, or at its first if it has a loop and is not large. `--!native` and `@native` ask for it at the first call. All engines of a process share the native code of the same source. Nothing about a script changes: results, error messages, line numbers and stack traces are the interpreter's.

## What a script author sees

- Nothing to turn on. A type on a parameter (`data: buffer`) helps native code; it is not checked at run time, as before.
- `NEOC_NATIVE=off` interprets everything, to find out whether native code is what is wrong. `NEOC_NATIVE=eager` compiles each function at its first call.
- Where the system gives no memory that may be executed, or the processor is not one Luau has a compiler for (it has them for arm64, and x86-64 with AVX), everything is interpreted.

## Why this one

| Considered | Why not |
|---|---|
| Compile every chunk as it loads (`luau-jit`) | Loading 3,600 lines takes three times as long, and 50 engines with them take three times the memory. |
| Only `--!native` and `@native` | A script has to know, and Lute's `@std` would have none. |
| Stay interpreted | Over ten kinds of work Luau then takes about a quarter longer, and loops over numbers up to 2.7 times as long. |
| Luau 0.748 (mlua 0.12.3) | It has no `integer` library any more, which scripts have, and is as fast with native code as 0.740. |

## Consequences

- Luau is built from a changed copy, `vendor/luau0-src`; its [NEOC.md](../../../../vendor/luau0-src/NEOC.md) lists each change and how to take a newer Luau.
- A function's constants lie in the same pages as its code, which can be executed. They are never writable while they can be.
- Native code has to be known to the unwinder of the system. The one of GCC 12 and older (Debian 12, Ubuntu 22.04) then takes one lock for each frame of each raised error: four threads that do nothing but raise errors get less than half as much done there. With GCC 14's (Debian 13) there is no difference.
- Luau's own assertions are off in a release build. A debug build, which the tests use, has them.

## How it is checked

The tests of `crates/neoc-vm-core/src/tune.rs`: when a function gets native code; that a script which looks at everything it can see says the same natively and interpreted; and engines that come and go on several threads.

## Related

- [Performance guide](../../../../_docs/performance/neoc.md) · [Measurements](../../../../_docs/performance/log/2026-12-23-native-code-for-hot-functions.md)
- [Story 030](../stories/030-run-my-lute-project-unchanged.md), the performance criterion
