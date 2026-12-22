# 2026-12-22 · A native module can wait without stopping the script

A native module can now give a script functions that suspend only the thread that calls them. Until now it could block the whole script, or give the script something to poll.

- **Conditions.** A neoc with `neoc_module::wait` (after 0.3.0) and a module built against the matching `neoc-module`. In an older neoc such a module fails as it loads with `this module needs a neoc whose modules can wait`, unless it provides for that itself.
- **What it saves.** In a web service that calls S3 and DynamoDB through native modules, waiting used 4 to 8 times less CPU time for each request than polling with `task.wait()`.
- **What it costs.** More CPU time than a call that blocks. For work that is over in microseconds, a plain function is faster.
- **It pays only when nothing polls.** With one polling loop left in the script, there was no measurable gain.

Practical consequence: make functions that wait with `neoc_module::wait::async_function`, and leave quick ones plain. Remove `while not f:ready()` loops from the script, all of them.

Evidence: [design 010](../../../crates/neoc/requirements/designs/010-native-modules-that-wait.md#evidence), [feature 010](../../../crates/neoc/features/010-use-a-native-module.feature) (`@ac-17` to `@ac-22`), [decision 043](../../../crates/neoc/requirements/decisions/043-native-modules-wait-through-the-host.md).
