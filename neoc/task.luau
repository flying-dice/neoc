--!strict
-- GENERATED from the schema of neoc 0.3.0 (mlua-ir). Do not edit: regenerate with
-- NEOC_REGENERATE=1 cargo test -p neoc-types --lib
-- The types of `require("@neoc/task")`.

--- A task: a function the scheduler runs alongside the others.
export type Task = {
	--- Cancel the task. `true` when this call cancelled it, `false` when it had already ended.
	cancel: (self: Task) -> boolean,
	--- Whether the task has ended: it returned, failed or was cancelled.
	is_finished: (self: Task) -> boolean,
	--- Wait for the task to end: the first value its function returned (as it is: a table is that table), or
	--- `nil` and why there is none. A task that has ended answers at once, every time.
	---
	--- ```luau
	--- local value, err = task.spawn(function() return 42 end):await()
	--- assert(value == 42 and err == nil)
	--- ```
	---
	--- Yields the calling coroutine while it waits.
	await: (self: Task) -> (unknown, TaskError?),
}

--- The kinds of `TaskError`.
export type TaskErrorKind = "cancelled" | "failed"

--- Why a task has no result.
export type TaskError =
	--- The task was cancelled before it ended.
	{ kind: "cancelled", message: string, op: string }
	--- The task raised an error, or a host function it called panicked.
	| { kind: "failed", reason: string, message: string, op: string }

local task: {
	--- Start `body` as a task, called with `args`. It runs at once, inside this call, until it first waits; the
	--- rest runs alongside the caller.
	---
	--- ```luau
	--- local order = {}
	--- local t = task.spawn(function()
	---     table.insert(order, "task")
	---     task.wait(0)
	---     return "done"
	--- end)
	--- table.insert(order, "caller")
	--- assert(t:await() == "done" and order[1] == "task")
	--- ```
	spawn: (body: (...any) -> ...any, ...any) -> Task,
	--- Queue `body`, called with `args`, to run after the code that is running now reaches a wait or ends.
	--- Deferred tasks start in the order they were queued, and take turns at their waits: one that waits lets the
	--- next one run, as Lute's `task.defer` does.
	defer: (body: (...any) -> ...any, ...any) -> Task,
	--- Run `body`, called with `args`, once `secs` seconds have passed. `secs` is read as `wait` reads it: not a
	--- number and negative are no delay, and more than 100 years is 100 years.
	---
	--- ```luau
	--- local late = task.delay(60, function() end)
	--- assert(late:cancel() and late:is_finished())
	--- ```
	delay: (secs: number, body: (...any) -> ...any, ...any) -> Task,
	--- Wait `secs` seconds without blocking other tasks; the seconds that actually passed. Not a number and
	--- negative are no wait at all (the task still gives the others a turn), and more than 100 years is 100 years.
	--- The wait is a timer of the scheduler's, as `@lute/task`'s is: it always yields, even when its time has passed
	--- by the time it is first polled, and it ends in a turn of its own, behind every task queued before it, in a task
	--- and in a function the host calls itself (a `NeoCloud` handler) alike. Where the script may not yield (in a
	--- `table.sort` comparator or a metamethod) it fails as Lute's does ("attempt to yield across metamethod/C-call
	--- boundary") and leaves no timer behind.
	---
	--- ```luau
	--- local slept = task.wait(0.01)
	--- assert(slept >= 0.01)
	--- ```
	---
	--- Yields the calling coroutine while it waits.
	wait: (secs: number) -> number,
	--- `task:cancel()`, as a function.
	cancel: (task: Task) -> boolean,
} = nil :: any

return task
