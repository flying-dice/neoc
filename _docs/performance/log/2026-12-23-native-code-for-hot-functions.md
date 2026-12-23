# 2026-12-23 · Native code for hot functions

On 6 December [native code was measured and not kept](2026-12-06-neoc-against-lute.md): compiling every chunk as it loads made start-up and loading slower. Compiling only functions that prove hot avoids that. This entry supersedes that one's conclusion on native code.

## Conditions

Local evidence: Linux arm64 containers on Docker Desktop, Apple silicon, two CPUs, on a machine with other work running. Versions alternate, and a ratio compares the best of five rounds. x86-64 and macOS were not measured. The workloads are plain Luau: numbers, records, strings, sorting, coroutines, a JSON codec, a template, buffers, short-lived trees and method calls.

## Observation

| Work | Before | After | Ratio |
| --- | ---: | ---: | ---: |
| numbers | 32.4 ms | 11.9 ms | 0.37 |
| buffers | 10.0 ms | 4.2 ms | 0.42 |
| methods | 55.4 ms | 28.3 ms | 0.51 |
| records | 23.6 ms | 14.0 ms | 0.59 |
| sorting | 47.8 ms | 28.5 ms | 0.60 |
| JSON codec | 26.1 ms | 17.4 ms | 0.67 |
| coroutines | 13.8 ms | 9.9 ms | 0.71 |
| short-lived trees | 20.0 ms | 14.9 ms | 0.75 |
| template | 35.0 ms | 28.8 ms | 0.82 |
| strings | 20.8 ms | 17.4 ms | 0.84 |

- Luau's assertions, which release builds used to check, were about 15% of the time.
- Loading 3,600 lines takes as long as before (7 to 8 ms). Compiling them all as they load takes 27 to 30 ms.
- The heap may now grow to 1.5 times what is alive before a collection has ended, instead of 2 times. A service with 60,000 records alive peaked at 32 MB instead of 47 MB at the same rate. In one quiet run its longest pauses (1 in 1,000) were 0.35 ms instead of 0.15 ms.
- `neoc run` of an empty script takes 2.1 ms instead of 2.5, and one more engine 375 KiB instead of 510: modules are built at their first `require`, and neoc's own Luau is compiled once.
- Splitting text into many small strings still takes about twice as long as in Python 3.15.
- Four VMs on four threads did 3.9 to 4 times the work of one: arithmetic, allocation, large tables.
- **Raised errors are the exception.** With native code and GCC 12's `libgcc`, four threads that only raise errors each took 2.8 times as long as one alone; without native code 1.2 times. With GCC 14's `libgcc` the two are the same.

## Consequence

Plain Luau runs faster with nothing to turn on. Typed parameters are now worth writing in hot code. The paired readings against Lute have not been repeated.

[Decision 046](../../../crates/neoc/requirements/decisions/046-hot-functions-get-native-code.md) · [What was changed in Luau](../../../vendor/luau0-src/NEOC.md)
