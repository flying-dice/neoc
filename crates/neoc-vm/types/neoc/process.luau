--!strict
-- GENERATED from the schema of neoc 0.3.0 (mlua-ir). Do not edit: regenerate with
-- NEOC_REGENERATE=1 cargo test -p neoc-vm --lib types
-- The types of `require("@neoc/process")`.

--- A process a script started, and the near ends of its standard streams. Copies of the handle are the same
--- process; it is killed when the last one is collected.
export type Child = {
	--- Send bytes to the process's standard input: `true` once the pipe has taken them all. Nothing is added:
	--- a protocol of lines needs its `\n`. At most 1 MiB a call (`invalid_input` past that). Writes are made
	--- one after the other, and a process that does not read its input makes the write wait.
	---
	--- `not_piped` when `stdin` is not a pipe; `closed` after `close_stdin()`, after `close()` and once the
	--- process has ended, also for a write that was waiting; `io` when the pipe refuses the bytes (the process
	--- closed its input). A write cannot be taken back: cancelling the task that waits in one does not stop
	--- it, and it may still be made.
	---
	--- Yields the calling coroutine while it waits.
	write: (self: Child, data: string | buffer) -> (boolean?, ProcessError?),
	--- Close the process's standard input: `true`. The process then reads the end of its input, which is how a
	--- program that reads until then is asked to finish. A write the pipe is taking is finished first; writes
	--- that wait behind it fail with `closed`. Closing again does nothing. `not_piped` when `stdin` is not a
	--- pipe.
	close_stdin: (self: Child) -> (boolean?, ProcessError?),
	--- Wait for the process's standard output and return it: the bytes the process wrote, at most `max` of
	--- them (from 1 to 65536, the default), as soon as there are any. The bytes are the process's own, and a
	--- read may end in the middle of a line or of a character.
	---
	--- `nil` without an error is the end of the output: every process that had the pipe open is gone or closed
	--- it, or `close()` was called. An error is a failure: `not_piped` when `stdout` is not a pipe, `io` when
	--- reading failed (the read after it is the end), `invalid_input` for a `max` out of range. At most 256 KiB
	--- of output wait to be read: a process that writes more waits in its write until the script reads. A read
	--- that is abandoned takes nothing.
	---
	--- ```luau
	--- local function output(child)
	---     local seen = ""
	---     while true do
	---         local bytes, err = child:read()
	---         assert(err == nil, tostring(err))
	---         if bytes == nil then
	---             return seen
	---         end
	---         seen ..= bytes
	---     end
	--- end
	--- ```
	---
	--- Yields the calling coroutine while it waits.
	read: (self: Child, max: number?) -> (string?, ProcessError?),
	--- `read` for the process's standard error, which has a buffer of its own.
	---
	--- Yields the calling coroutine while it waits.
	read_stderr: (self: Child, max: number?) -> (string?, ProcessError?),
	--- The operating system's id of the process, while it runs. `nil` once it has ended or `close()` was
	--- called: the number is then the operating system's to give to another process.
	id: (self: Child) -> number?,
	--- Wait for the process to end and return how it ended. It does not close the process's input: a process
	--- that reads to the end of its input needs `close_stdin()` first. It may be called again, and after
	--- `close()`: the answer is the same. The output can outlive the process (a child of it still writes):
	--- read to the end for all of it. `io` when the operating system does not say how the process ended.
	---
	--- Yields the calling coroutine while it waits.
	wait: (self: Child) -> (ExitStatus?, ProcessError?),
	--- Kill the process: on Unix it and every process in its group (those it started, unless they moved to a
	--- group of their own) are sent the kill they cannot refuse (`SIGKILL`); on Windows the process alone is
	--- terminated. It returns at once: `wait()` says when the process is gone. Once `wait()` has said so, a
	--- kill does nothing, and what the process left behind runs on. To ask a process to finish instead, close
	--- its input (`close_stdin`) or tell it in its own protocol.
	kill: (self: Child) -> (),
	--- Kill the process as `kill()` does and let go of its streams: output not yet read is dropped, every
	--- `read` and `read_stderr`, waiting or later, returns `nil`, and `write` fails with `closed`. `wait()`
	--- still says how the process ended. Closing again does nothing. A process is also closed when its handle
	--- is collected, and when the engine shuts down.
	close: (self: Child) -> (),
}

--- What was closed.
--- - `stdin`: The process's input: by `close_stdin()` or `close()`, or because the process has ended.
--- - `engine`: The engine: the script was shut down, and it starts nothing more.
export type Closed = "stdin" | "engine"

--- A command: the program to start and what it is started with.
export type Command = {
	--- The program: a path, or a name looked up in `PATH`.
	program: string,
	--- Its arguments, at most 1024. No shell reads them, so nothing in them is expanded or split.
	args: { string }?,
	--- The directory it starts in; the engine's working directory when not given.
	cwd: string?,
	--- Variables added to the environment the engine's process has, replacing one of the same name. At most
	--- 1024.
	env: { [string]: string }?,
	--- Start from an empty environment: the process has only what `env` gives it.
	clear_env: boolean?,
	--- Its standard input; `"piped"` when not given.
	stdin: Stdio?,
	--- Its standard output; `"piped"` when not given.
	stdout: Stdio?,
	--- Its standard error; `"piped"` when not given.
	stderr: Stdio?,
}

--- How a process ended (`std::process::ExitStatus`).
export type ExitStatus = {
	--- The code it ended with by itself; none when a signal ended it.
	code: number?,
	--- The number of the signal that ended it; none when it ended by itself, and always on Windows.
	signal: number?,
	--- It ended by itself with code 0.
	success: boolean,
}

--- The kinds of `ProcessError`.
export type ProcessErrorKind = "invalid_input" | "spawn" | "not_piped" | "closed" | "io" | "other"

--- Why a call of this module failed. The kind is stable; `reason` is the operating system's wording, for a
--- log, and may change.
export type ProcessError =
	--- An option or an argument was refused before anything was started or sent.
	{ kind: "invalid_input", reason: string, message: string, op: string }
	--- The program could not be started.
	| { kind: "spawn", cause: SpawnCause, reason: string, message: string, op: string }
	--- The stream is not a pipe: the command was started with `"null"` or `"inherit"` for it.
	| { kind: "not_piped", stream: Stream, message: string, op: string }
	--- The process's input or the engine is closed.
	| { kind: "closed", what: Closed, message: string, op: string }
	--- Reading from a stream or writing to it failed, or the operating system did not say how the process
	--- ended.
	| { kind: "io", reason: string, message: string, op: string }
	--- Anything else, reported and never hidden.
	| { kind: "other", reason: string, message: string, op: string }

--- Why a program could not be started.
--- - `not_found`: There is no such program: not at the path, or not in `PATH`.
--- - `permission_denied`: The program is there and may not be run.
--- - `no_directory`: `cwd` does not exist or is not a directory.
--- - `other`: Anything else the operating system refused the process for.
export type SpawnCause = "not_found" | "permission_denied" | "no_directory" | "other"

--- What one of a process's three standard streams is (`std::process::Stdio`).
--- - `piped`: A pipe between the process and the script.
--- - `null`: Nothing: the process reads the end of its input at once, and what it writes is thrown away.
--- - `inherit`: The engine's own stream.
export type Stdio = "piped" | "null" | "inherit"

--- One of a process's three standard streams.
--- - `stdin`: Its standard input.
--- - `stdout`: Its standard output.
--- - `stderr`: Its standard error.
export type Stream = "stdin" | "stdout" | "stderr"

local process: {
	--- Start a program: a `Child`. No shell reads the command, so nothing in it is expanded or split.
	---
	--- A piped output that nobody reads stops the process once 256 KiB of it wait: read it, or do not pipe it.
	--- The process runs as the engine's user and can do what that user can: a script given this module is trusted
	--- with the machine.
	---
	--- Errors: `invalid_input` for a command the operating system would not take (an empty program, a NUL byte,
	--- more than 1024 arguments or variables), `spawn` when the program could not be started (`cause` says whether
	--- there is no such program, it may not be run, or `cwd` is not a directory), `closed` when the engine has
	--- shut down.
	---
	--- The process is killed, and its streams let go of, by `close()`, when the handle is collected, and when the
	--- engine shuts down. On Unix it is started in a process group of its own, which a kill reaches as a whole.
	--- That group is not the foreground of the engine's terminal: a Ctrl-C typed there does not reach the process
	--- (a script that should end on one kills its processes itself), and a process that reads an inherited `stdin`
	--- which is that terminal is stopped by it.
	---
	--- ```luau
	--- local child, err = process.spawn({ program = "neoc-no-such-program", args = { "--version" } })
	--- assert(child == nil and err ~= nil and err.kind == "spawn" and err.cause == "not_found")
	--- ```
	---
	--- Yields the calling coroutine while it waits.
	spawn: (command: Command) -> (Child?, ProcessError?),
} = nil :: any

return process
