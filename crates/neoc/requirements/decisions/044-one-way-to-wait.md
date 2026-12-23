---
type: decision
status: proposed
---

# There is one way to wait, whoever resumes the coroutine

Proposed, for review. A function that a library calls from its own threads runs in a VM of its own, in a coroutine that the library's thread resumes, not neoc's scheduler. A call that waited had three forms: one for the scheduler, one for a library's coroutine, and one that held its thread. A module with functions for other threads used the last one in the main script too, so two coroutines of the main script could not wait at the same time.

**Whoever resumes a coroutine goes on with what it waits for.** The call yields the work, as a function to poll and its state, to whoever resumes the coroutine:

| The coroutine | Who polls its work | Who resumes it |
|---|---|---|
| The main script, a task | the scheduler, on the script's thread | the scheduler |
| One the script made, in any VM | the scheduler of that VM | the scheduler of that VM; whoever called `coroutine.resume` goes on at the first wait, as in Lute |
| A function a library calls as a future | the library's own task, on its own thread | the same task, on whichever thread it is by then |

The work is polled with the same function in each case, so a module has one implementation. Nothing holds its thread: where a coroutine may not yield, the call raises an error, as Lua does.

A VM that a library's threads take turns in has a scheduler too. neoc's own runtime runs its loop, but each step is done as other visits to that VM are: by whoever may enter it, or by whoever is in it before they leave. No thread waits for the VM.

## Why this one

| Considered | Why not |
|---|---|
| The scheduler resumes every coroutine | Each wait in a library's function would cross to neoc's threads and back. |
| Hold the thread where nobody resumes | It stops the script's other coroutines, and with as many such calls as threads, everything. |
| Poll the work outside the VM, enter only when it is ready | What is polled may use the VM. It saves an entry only for work that is woken more than once. |

## How many VMs

One for each processor, as before, and one more when a function has waited 10 ms for its turn, for it may be waiting for another function's call. None is taken away. Measured on two processors, with other work on the machine:

- Two, four or eight VMs made no difference of 5% or more in a service's favour (processor time for a request that waits for Redis once or five times, 16 and 64 at once), nor did they for eight threads that only compute.
- Waiting 1, 10 or 100 ms before adding one made no clear difference to threads that only compute.
- One that is left over takes about 0.7 MB. It takes a chain of functions, each waiting for the next, to make many: 100 deep left 69 MB.
- Trying the VMs that are left over last, so that they lie idle, gained less than 1%. It was not kept.

## Consequences

- `coroutine.wrap(function() future:await() end)()` in a library's function returns at the wait, as in the main script. It held the thread before.
- A plain (not `async`) function a library calls cannot wait, as in Rust.

## Related

- [Decision 043](043-native-modules-wait-through-the-host.md)
- [Story 010](../stories/010-use-a-native-module.md), criteria 23 to 25
