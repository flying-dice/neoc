--!strict
-- GENERATED from the schema of neoc 0.3.0 (mlua-ir). Do not edit: regenerate with
-- NEOC_REGENERATE=1 cargo test -p neoc-vm --lib types
-- The types of `require("@neoc/env")`.

--- The kinds of `ArgsError`.
export type ArgsErrorKind = "malformed"

--- Why the script's arguments cannot be read.
export type ArgsError =
	--- The host set `_NEOC_ARGS` to something that is not a list of strings.
	{ kind: "malformed", message: string, op: string }

--- The kinds of `CurrentDirError`.
export type CurrentDirErrorKind = "not_found" | "permission_denied" | "other"

--- Why the current directory cannot be named.
export type CurrentDirError =
	--- The directory the process was in is gone.
	{ kind: "not_found", message: string, op: string }
	--- The process may not read its current directory.
	| { kind: "permission_denied", message: string, op: string }
	--- The operating system refused for another reason.
	| { kind: "other", reason: string, message: string, op: string }

--- The kinds of `HomeDirError`.
export type HomeDirErrorKind = "not_found"

--- Why there is no home directory to name.
export type HomeDirError =
	--- The platform does not say where the user's home is.
	{ kind: "not_found", message: string, op: string }

--- The kinds of `VarError`.
export type VarErrorKind = "not_present" | "not_unicode"

--- Why an environment variable has no value to give.
export type VarError =
	--- The variable is not set.
	{ kind: "not_present", name: string, message: string, op: string }
	--- The variable is set, to something that is not Unicode text.
	| { kind: "not_unicode", name: string, message: string, op: string }

local env: {
	--- Target operating system (`"linux"`, `"macos"`, `"windows"`, ...).
	os: string,
	--- Target CPU architecture (`"x86_64"`, `"aarch64"`, ...).
	arch: string,
	--- Target OS family (`"unix"` or `"windows"`).
	family: string,
	--- Executable file suffix for the target (`".exe"` on Windows, empty elsewhere).
	exe_suffix: string,
	--- Dynamic-library file name prefix for the target (`"lib"` on Unix, empty on Windows).
	dll_prefix: string,
	--- Dynamic-library file name suffix for the target (`".so"`, `".dylib"`, `".dll"`).
	dll_suffix: string,
	--- The current user's home directory.
	home_dir: () -> (string?, HomeDirError?),
	--- The platform's directory for temporary files.
	temp_dir: () -> string,
	--- The process's current working directory.
	current_dir: () -> (string?, CurrentDirError?),
	--- The value of the environment variable `key`.
	---
	--- ```luau
	--- local value, err = env.var("_SURELY_NOT_SET_")
	--- assert(value == nil and err ~= nil and err.kind == "not_present" and err.name == "_SURELY_NOT_SET_")
	--- ```
	var: (key: string) -> (string?, VarError?),
	--- Every environment variable by name, leaving out those whose name or value is not Unicode text.
	vars: () -> { [string]: string },
	--- The command-line arguments given to the script; none when the host passed none.
	---
	--- Raises `ArgsError` when it fails; `pcall` catches it.
	args: () -> { string },
} = nil :: any

return env
