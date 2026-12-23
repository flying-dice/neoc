# 2026-12-23 · A call that waits does so the same way everywhere

A call into a native module that waits now gives its thread back wherever it is made: in the main script, in a coroutine, or in a function that a library calls from its own threads. Until now a module with functions for other threads held the main script's thread while it waited, so two coroutines there could not wait at the same time.

- **Conditions.** A neoc and a module that both have `neoc_module::wait::awaits` (after 0.3.0).
- **What changes in a script.** In a function that a library calls, `coroutine.wrap(function() future:await() end)()` returns at the wait, as in the main script. It used to hold the thread. The coroutine goes on by itself, also after the function has returned.
- **What else works now.** neoc's own functions that wait can be called in a function that a library calls as a future.
- **What it costs.** No more than before, and no less: in a web handler with five Redis reads the CPU time was 0.96 of what it was, with rounds from 0.90 to 1.06.

Practical consequence: to do two things at once, start coroutines and wait in each. If a function must not return before they are done, have it wait for something they signal.

Evidence: [decision 044](../../../crates/neoc/requirements/decisions/044-one-way-to-wait.md), [the tests](../../../crates/neoc-vm-core/src/moved_tests.rs).
