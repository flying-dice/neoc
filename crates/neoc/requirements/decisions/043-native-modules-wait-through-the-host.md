---
type: decision
status: proposed
---

# A native module waits through the host's own async functions

Proposed, for review. A native module cannot make an async function: mlua does not offer them in module mode. Its choices today are to block the VM, or to hand the script something to poll (`while not f:ready() do task.wait() end`). The first stops every other thread. The second needs a scheduler to sleep with, so a script that uses native modules alone cannot do it, and every author has to write the loop.

**neoc lends modules what its own async functions use.** It publishes one function in the Lua registry, `neoc.suspending`, as it already publishes the array metatable. A module gives it the steps of its work and gets back a Lua function that suspends its caller. The `neoc-module` crate wraps this in ordinary Rust: a future in, a Lua function out.

## Why this one

| Considered | Why not |
|---|---|
| Polling in the script | It wakes for as long as anything waits, needs `@lute/task`, and every author has to write the loop. |
| Blocking calls on other threads, with a callback | The callback has to run on the VM's thread, which needs the same waking from the host. |
| mlua's `async` in module mode | mlua refuses it; it would have to change there. The module's futures would still be polled by a scheduler that knows nothing of them. |
| A C API of neoc's own for its scheduler | A larger promise to keep, and it fixes how the scheduler works. This one promises a waker and one function. |

## Consequences

- A module built against the new `neoc-module` that waits needs a neoc that has this. An older one says so as the module loads.
- Modules that do not wait are not affected: the ABI string does not change.
- neoc's scheduler and permissions see a wait in a module as they see any other. Tracing is an open question of [design 010](../designs/010-native-modules-that-wait.md#open-questions).

## Related

- [Design 010](../designs/010-native-modules-that-wait.md)
- [Story 010](../stories/010-use-a-native-module.md), criteria 17 to 22
