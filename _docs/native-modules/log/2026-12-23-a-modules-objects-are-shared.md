# 2026-12-23 · An object a module holds is one object for all threads

A Rust object that threads may share is now one object for the whole script when a Luau module holds it. Until now the module ran again in each VM that a library's threads used, so `local cache = Map.new()` in a module silently made a cache for each VM. The same object captured directly by the function was already shared.

- **Conditions.** A script's function that a library calls from its own threads, and an object whose Rust type is `Send` and `Sync`. The module has to be required before the function is handed to the library; one that the function itself requires still runs in each VM.
- **What a module keeps in Lua** (tables, buffers, variables) is each VM's own. It now starts as it was when the function was handed over, and the module's top level does not run again.
- **What belongs to one thread** (a coroutine, an object of a type that is not shared) used to be made again. Using it now raises an error that names it.
- **Does it scale?** A map of 1,000 strings, filled in one VM and read by all of them from a module: 2.3 million reads a second on one core, 4.1 on two, 5.6 on four (medians of five rounds). Within each round that is 1.8 and 3.7 times one core for a map with one lock, 1.9 and 2.8 for a map in 64 parts. A plain Lua table for each thread, with nothing shared, gained 1.9 and 2.7, so the shared map was not what limited it. The machine was busy and rounds differed by up to three times; treat these as "it scales", not as exact factors.
- **The lock is not the limit yet.** The same map read from Rust alone gets slower with threads (29 million a second on one core, 6 on four) because one lock is passed between cores. A script's call costs far more than the lock, so it does not show there.

Practical consequence: put a cache in a module and use it from anywhere. For counters and tables that all threads must see, use a Rust object, not a Lua table.

Evidence: [decision 045](../../../crates/neoc/requirements/decisions/045-a-module-goes-along-as-it-is.md), [the tests](../../../crates/neoc-vm-core/src/moved_tests.rs).
