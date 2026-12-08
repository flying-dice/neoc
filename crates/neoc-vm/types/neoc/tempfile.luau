--!strict
-- GENERATED from the schema of neoc 0.3.0 (mlua-ir). Do not edit: regenerate with
-- NEOC_REGENERATE=1 cargo test -p neoc-vm --lib types
-- The types of `require("@neoc/tempfile")`.

--- A temporary directory. It is removed with everything in it when the handle is closed or collected, unless
--- it was kept. `tostring` gives `TempDir(<path>)`.
export type TempDir = {
	--- The directory's absolute path. It stays the same, also after `keep` and `close`.
	path: (self: TempDir) -> string,
	--- Keep the directory: it is no longer removed with the handle. Returns its path. A handle that was kept
	--- or closed before is `closed`.
	keep: (self: TempDir) -> (string?, TempError?),
	--- Remove the directory and everything in it now. This is how a script learns that it could not be
	--- removed: a handle that is collected removes it silently. Closing again, or after `keep`, does nothing.
	close: (self: TempDir) -> (boolean?, TempError?),
}

--- The kinds of `TempError`.
export type TempErrorKind = "not_found" | "permission_denied" | "invalid_input" | "closed" | "other"

--- Why a temporary file or directory could not be made, kept or removed. The kind is the operating system's.
export type TempError =
	--- The parent directory does not exist.
	{ kind: "not_found", reason: string, message: string, op: string }
	--- The process may not write there.
	| { kind: "permission_denied", reason: string, message: string, op: string }
	--- The prefix or the suffix is not part of a file name (it holds a path separator, say).
	| { kind: "invalid_input", reason: string, message: string, op: string }
	--- The handle no longer owns anything: it was kept or closed before.
	| { kind: "closed", message: string, op: string }
	--- Any other failure.
	| { kind: "other", reason: string, message: string, op: string }

--- A temporary file. It is removed when the handle is closed or collected, unless it was kept. `tostring`
--- gives `TempFile(<path>)`.
export type TempFile = {
	--- The file's absolute path. It stays the same, also after `keep` and `close`.
	path: (self: TempFile) -> string,
	--- Keep the file: it is no longer removed with the handle. Returns its path. A handle that was kept or
	--- closed before is `closed`.
	keep: (self: TempFile) -> (string?, TempError?),
	--- Remove the file now. Closing again, or after `keep`, does nothing.
	close: (self: TempFile) -> (boolean?, TempError?),
}

--- Where a temporary file or directory is made and how it is named.
export type TempOptions = {
	--- What the name starts with; `.tmp` when not given. The rest of the name is random.
	prefix: string?,
	--- What the name ends with; nothing when not given.
	suffix: string?,
	--- The directory to make it in; the system's temporary directory when not given.
	dir: string?,
}

local tempfile: {
	--- Make a temporary file.
	---
	--- ```luau
	--- local file = assert(tempfile.tempfile({ prefix = "report-", suffix = ".csv" }))
	--- assert(file:close())
	--- ```
	tempfile: (opts: TempOptions?) -> (TempFile?, TempError?),
	--- Make a temporary directory.
	---
	--- ```luau
	--- local dir = assert(tempfile.tempdir())
	--- local kept = assert(dir:keep()) -- now the script's to remove
	--- local _, err = dir:keep()
	--- assert(kept == dir:path() and err ~= nil and err.kind == "closed")
	--- ```
	tempdir: (opts: TempOptions?) -> (TempDir?, TempError?),
} = nil :: any

return tempfile
