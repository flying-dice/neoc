# Async wrappers take coroutine.yield from the script's globals

- **What:** mlua 0.12.2 builds each async function's wrapper with `globals().coroutine.yield`. In an engine whose globals are the script's own table, a script that sets `coroutine = nil`, or a fake `yield`, before a module's first use breaks or hijacks every async call.
- **neoc:** mlua-ir lets the host make every async function (`Host::async_function`; mlua-ir 68e9248, 22c03a3, f54e066) and neoc makes them over the frozen built-ins: [design 008](../../crates/neoc/requirements/designs/008-module-authoring-process.md) gap C4, module track M2 and M3 in [story 030](../../crates/neoc/requirements/stories/030-run-my-lute-project-unchanged.md); [story 001](../../crates/neoc/requirements/stories/001-run-with-only-allowed-modules.md) criterion 7 holds it. A native module loaded at run time still links its own mlua-ir without neoc's host (pending).
- **Found:** module authoring analysis, 2026-12-06.
