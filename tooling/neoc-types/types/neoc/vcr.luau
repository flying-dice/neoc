--!strict
-- GENERATED from the schema of neoc 0.3.0 (mlua-ir). Do not edit: regenerate with
-- NEOC_REGENERATE=1 cargo test -p neoc-types --lib
-- The types of `require("@neoc/vcr")`.

--- A cassette, in the mode it was opened in.
export type Cassette = {
	--- Play the call `key`: run `call` and record its result and error (recording), return what was recorded
	--- without running it (replaying), or only run it (off). A key is played once. Raises a `PlayError`;
	--- what `call` raises is raised as it is, and nothing is recorded.
	---
	--- ```luau
	--- local decoded, err = tape:play("base64.decode.hello", function()
	---     return base64.decode("aGVsbG8=")
	--- end)
	--- ```
	---
	--- Yields the calling coroutine while it waits.
	---
	--- Raises `PlayError` when it fails; `pcall` catches it.
	play: (self: Cassette, key: string, call: () -> ...any) -> (unknown, unknown),
}

--- The kinds of `CassetteError`.
export type CassetteErrorKind = "not_found" | "io" | "malformed"

--- Why a cassette was not opened.
export type CassetteError =
	--- There is no file to replay: nothing was recorded there yet.
	{ kind: "not_found", path: string, message: string, op: string }
	--- The file cannot be read (to replay) or written (to record).
	| { kind: "io", path: string, reason: string, message: string, op: string }
	--- The file to replay is not a cassette.
	| { kind: "malformed", path: string, reason: string, message: string, op: string }

--- Which cassette to open, by `mode`.
export type Config =
	--- Run every call and record what it returns. The file is written at once (empty, replacing one already
	--- there) and again after every call.
	{ mode: "record", path: string }
	--- Return what was recorded; no call is run.
	| { mode: "replay", path: string }
	--- Run every call and record nothing.
	| { mode: "off", path: string? }

--- The kinds of `PlayError`.
export type PlayErrorKind = "duplicate_key" | "missing_key" | "too_many_results" | "not_plain_data" | "io"

--- Why a call was not played. Raised: what `play` returns is the call's own result and error.
export type PlayError =
	--- The cassette already played this key: a second call would replace the first, or replay it again.
	{ kind: "duplicate_key", key: string, message: string, op: string }
	--- The cassette being replayed has no call under this key.
	| { kind: "missing_key", key: string, message: string, op: string }
	--- The call returned more than a result and an error.
	| { kind: "too_many_results", key: string, count: number, message: string, op: string }
	--- What the call returned cannot be written to a cassette: a function, a userdata, a buffer, a table that
	--- contains itself.
	| { kind: "not_plain_data", key: string, reason: string, message: string, op: string }
	--- The cassette file cannot be written.
	| { kind: "io", path: string, reason: string, message: string, op: string }

local vcr: {
	--- Open a cassette. With `NEOC_VCR=off` in the environment it is an `off` one, whatever `config` says.
	---
	--- ```luau
	--- local tape = assert(vcr.cassette({ path = "cassettes/base64.json", mode = "replay" }))
	--- ```
	cassette: (config: Config) -> (Cassette?, CassetteError?),
} = nil :: any

return vcr
