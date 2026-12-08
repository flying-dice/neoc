--!strict
-- GENERATED from the schema of neoc 0.3.0 (mlua-ir). Do not edit: regenerate with
-- NEOC_REGENERATE=1 cargo test -p neoc-vm --lib types
-- The types of `require("@neoc/workers")`.

--- A signal that fires once and stays fired. Copies of the handle are the same signal.
export type ShutdownSignal = {
	--- Whether the signal has fired.
	is_fired: (self: ShutdownSignal) -> boolean,
	--- Wait until the signal fires; at once when it already has.
	---
	--- Yields the calling coroutine while it waits.
	wait: (self: ShutdownSignal) -> (),
}

local workers: {
	--- The signal that fires when the program is asked to stop (Ctrl-C).
	---
	--- ```luau
	--- local stopping = workers.on_shutdown()
	--- assert(not stopping:is_fired())
	--- ```
	on_shutdown: () -> ShutdownSignal,
} = nil :: any

return workers
