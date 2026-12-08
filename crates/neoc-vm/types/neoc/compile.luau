--!strict
-- GENERATED from the schema of neoc 0.3.0 (mlua-ir). Do not edit: regenerate with
-- NEOC_REGENERATE=1 cargo test -p neoc-vm --lib types
-- The types of `require("@neoc/compile")`.

--- What to bundle, and where to.
export type Bundle = {
	--- The Lua source file the executable runs.
	entrypoint: string,
	--- The executable to write; a file already there is replaced.
	output: string,
}

--- The kinds of `BundleError`.
export type BundleErrorKind = "entrypoint_unreadable" | "stub_unreadable" | "too_large" | "output_unwritable"

--- Why an executable was not built.
export type BundleError =
	--- The source file cannot be read: it is not there, or not this process's to read.
	{ kind: "entrypoint_unreadable", path: string, reason: string, message: string, op: string }
	--- The running binary, which every bundle starts with, cannot be found or read.
	| { kind: "stub_unreadable", reason: string, message: string, op: string }
	--- The source is larger than a bundle can hold (4 GiB).
	| { kind: "too_large", message: string, op: string }
	--- The executable cannot be written, or cannot be made executable.
	| { kind: "output_unwritable", path: string, reason: string, message: string, op: string }

local compile: {
	--- Build a standalone executable: a copy of the running binary that runs the source at `entrypoint`. When the
	--- running script is under a permission policy (`neoc run`), the executable carries the modules granted for good (never an "allow once" answer)
	--- and refuses any other at run time.
	---
	--- ```luau
	--- assert(compile.bundle({ entrypoint = "main.lua", output = "my-app" }))
	--- ```
	bundle: (bundle: Bundle) -> (boolean?, BundleError?),
} = nil :: any

return compile
