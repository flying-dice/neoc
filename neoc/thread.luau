--!strict
-- GENERATED from the schema of neoc 0.3.0 (mlua-ir). Do not edit: regenerate with
-- NEOC_REGENERATE=1 cargo test -p neoc-types --lib
-- The types of `require("@neoc/thread")`.
local collections = require("./collections")
local net = require("./net")

--- The kinds of `AwaitError`.
export type AwaitErrorKind = "failed" | "terminated" | "already_awaited"

--- Why a worker has no result.
export type AwaitError =
	--- The worker raised an error, a host function it called panicked, its engine could not be built, or it
	--- returned what is not plain data.
	{ kind: "failed", reason: string, message: string, op: string }
	--- The worker was terminated, or its script was shut down.
	| { kind: "terminated", message: string, op: string }
	--- The result was already taken by an earlier `await`.
	| { kind: "already_awaited", message: string, op: string }

--- A worker's line to the script that started it.
export type Channel = {
	--- Send plain data to the parent, which reads it with `worker:receive()`. Raises a `ChannelError` when the
	--- parent has let go of the worker.
	---
	--- Raises `ChannelError` when it fails; `pcall` catches it.
	send: (self: Channel, value: any) -> (),
	--- Wait for a message from the parent. Once the parent has let go of the worker: `nil` and a `closed`
	--- error.
	---
	--- Yields the calling coroutine while it waits.
	receive: (self: Channel) -> (unknown, ChannelError?),
}

--- The kinds of `ChannelError`.
export type ChannelErrorKind = "closed"

--- Why a message could not be sent or received.
export type ChannelError =
	--- The other side has exited: nothing reads what is sent, and nothing more will arrive.
	{ kind: "closed", message: string, op: string }

--- State a worker shares with the script that started it: a handle on the same map, counter or socket.
export type Shared = collections.Map | collections.Counter | net.TcpListener

--- The kinds of `SpawnError`.
export type SpawnErrorKind = "unreadable" | "no_worker_engine" | "no_runtime"

--- Why a worker could not be started.
export type SpawnError =
	--- The worker's script could not be read.
	{ kind: "unreadable", path: string, reason: string, message: string, op: string }
	--- This engine's embedder has not said how a worker's engine is built, so its scripts cannot start one.
	| { kind: "no_worker_engine", message: string, op: string }
	--- The call was made outside the async runtime that would run the worker.
	| { kind: "no_runtime", message: string, op: string }

--- How a worker is started.
export type SpawnOptions = {
	--- What the worker's script is called in its errors and stack traces. When not given: the path for
	--- `spawn_file`, `thread:worker` for `spawn`.
	name: string?,
}

--- A worker, as the script that started it sees it.
export type Worker = {
	--- Send plain data to the worker, which reads it with `thread.parent():receive()`. Raises a `ChannelError`
	--- when the worker has exited.
	---
	--- Raises `ChannelError` when it fails; `pcall` catches it.
	send: (self: Worker, value: any) -> (),
	--- Wait for a message from the worker. Once it has exited and every message was read: `nil` and a `closed`
	--- error.
	---
	--- Yields the calling coroutine while it waits.
	receive: (self: Worker) -> (unknown, ChannelError?),
	--- Wait for the worker to end; what its script returned.
	---
	--- Yields the calling coroutine while it waits.
	await: (self: Worker) -> (unknown, AwaitError?),
	--- Abort the worker at once. An `await` after it gives a `terminated` error.
	terminate: (self: Worker) -> (),
}

local thread: {
	--- Start a worker: a new Lua VM that runs `source` alongside this one. `args` (plain data) is the script's
	--- `...`; each handle in `shared` is the worker's under the same name in `thread.shared()`.
	---
	--- ```luau
	--- local worker = assert(thread.spawn("local n = ... return n * 2", 21))
	--- local doubled, err = worker:await()
	--- assert(doubled == 42 and err == nil)
	--- ```
	spawn: (source: string, args: any?, shared: { [string]: Shared }?, options: SpawnOptions?) -> (Worker?, SpawnError?),
	--- `spawn`, with the script read from the file at `path`.
	spawn_file: (path: string, args: any?, shared: { [string]: Shared }?, options: SpawnOptions?) -> (Worker?, SpawnError?),
	--- In a worker: the channel to the script that started it. `nil` in a script that is not a worker.
	parent: () -> Channel?,
	--- In a worker: the handles it was started with, by name. Empty when none were, and in a script that is not a
	--- worker.
	shared: () -> { [string]: Shared },
	--- How many threads the process can usefully run at once (the logical cores it may use). At least 1.
	---
	--- ```luau
	--- assert(thread.available_parallelism() >= 1)
	--- ```
	available_parallelism: () -> number,
} = nil :: any

return thread
