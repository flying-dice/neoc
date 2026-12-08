--!strict
-- GENERATED from the schema of neoc 0.3.0 (mlua-ir). Do not edit: regenerate with
-- NEOC_REGENERATE=1 cargo test -p neoc-vm --lib types
-- The types of `require("@neoc/io")`.

--- The kinds of `IoError`.
export type IoErrorKind = "not_found" | "permission_denied" | "already_exists" | "invalid_input" | "invalid_data" | "timed_out" | "interrupted" | "unexpected_eof" | "write_zero" | "broken_pipe" | "out_of_memory" | "unsupported" | "other"

--- Why reading or writing failed. The kind is the operating system's; `reason` is what it said.
export type IoError =
	--- What was asked for does not exist.
	{ kind: "not_found", reason: string, message: string, op: string }
	--- The process may not do this.
	| { kind: "permission_denied", reason: string, message: string, op: string }
	--- What was to be made is already there.
	| { kind: "already_exists", reason: string, message: string, op: string }
	--- An argument is not one the operation takes.
	| { kind: "invalid_input", reason: string, message: string, op: string }
	--- The bytes read are not what they should be.
	| { kind: "invalid_data", reason: string, message: string, op: string }
	--- The operation took too long.
	| { kind: "timed_out", reason: string, message: string, op: string }
	--- The operation was interrupted; it can be tried again.
	| { kind: "interrupted", reason: string, message: string, op: string }
	--- The source ended before everything expected was read.
	| { kind: "unexpected_eof", reason: string, message: string, op: string }
	--- The sink took none of the bytes it was given.
	| { kind: "write_zero", reason: string, message: string, op: string }
	--- The other end of the pipe is closed.
	| { kind: "broken_pipe", reason: string, message: string, op: string }
	--- There is not enough memory for what was asked.
	| { kind: "out_of_memory", reason: string, message: string, op: string }
	--- The platform cannot do this.
	| { kind: "unsupported", reason: string, message: string, op: string }
	--- Any other failure.
	| { kind: "other", reason: string, message: string, op: string }

--- A source of bytes, read front to back. Copies of the handle read the same source.
export type Reader = {
	--- Up to `n` bytes (fewer when the source has fewer at hand, and never more than 16 MiB at once), or `nil`
	--- at the end.
	---
	--- ```luau
	--- local reader = io.from_string("hello world")
	--- assert(reader:read(5) == "hello" and reader:read(100) == " world" and reader:read(1) == nil)
	--- ```
	read: (self: Reader, n: number) -> (string?, IoError?),
	--- The next line without its line ending (`\n` or `\r\n`), or `nil` at the end.
	---
	--- ```luau
	--- local reader = io.from_string("one\r\ntwo")
	--- assert(reader:read_line() == "one" and reader:read_line() == "two" and reader:read_line() == nil)
	--- ```
	read_line: (self: Reader) -> (string?, IoError?),
	--- Everything left in the source, as one string.
	read_all: (self: Reader) -> (string?, IoError?),
}

--- A sink for bytes. Copies of the handle write to the same sink.
export type Writer = {
	--- Write all of `data`.
	write: (self: Writer, data: string | buffer) -> (boolean?, IoError?),
	--- Hand any buffered bytes to the underlying sink.
	flush: (self: Writer) -> (boolean?, IoError?),
	--- Everything written so far, when the writer keeps it in memory (`io.buffer()`); `nil` for a writer that
	--- hands its bytes on (a file).
	---
	--- ```luau
	--- local sink = io.buffer()
	--- assert(sink:contents() == "")
	--- sink:write("hello, ")
	--- sink:write("world")
	--- assert(sink:contents() == "hello, world")
	--- ```
	contents: (self: Writer) -> string?,
}

local io: {
	--- A writer that keeps what it is given in memory, for anything that takes a writer; `contents()` reads it
	--- back. A native module's stream argument takes it too.
	---
	--- ```luau
	--- local sink = io.buffer()
	--- assert(io.copy(io.from_string("abc"), sink) == 3)
	--- assert(sink:contents() == "abc")
	--- ```
	buffer: () -> Writer,
	--- A reader over the bytes of `data`, for anything that takes a reader.
	---
	--- ```luau
	--- assert(io.from_string("hello"):read_all() == "hello")
	--- ```
	from_string: (data: string | buffer) -> Reader,
	--- Copy everything left in `reader` to `writer`; how many bytes that was.
	copy: (reader: Reader, writer: Writer) -> (number?, IoError?),
} = nil :: any

return io
