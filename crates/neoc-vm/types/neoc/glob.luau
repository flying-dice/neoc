--!strict
-- GENERATED from the schema of neoc 0.3.0 (mlua-ir). Do not edit: regenerate with
-- NEOC_REGENERATE=1 cargo test -p neoc-vm --lib types
-- The types of `require("@neoc/glob")`.

--- Which entries a scan reports.
--- - `file`: Files only.
--- - `dir`: Directories only.
--- - `any`: Everything: files, directories, symlinks.
export type EntryType = "file" | "dir" | "any"

--- A compiled pattern. `tostring` gives the pattern.
export type Glob = {
	--- Whether `path` matches the pattern. `\` in `path` is a separator, as `/` is.
	is_match: (self: Glob, path: string) -> boolean,
	--- Walk a directory (the current one, or `opts.cwd`) and return the paths under it that match, as
	--- `glob.scan` does.
	scan: (self: Glob, opts: ScanOptions?) -> (Scan?, ScanError?),
}

--- The statics of `Glob`.
export type GlobStatics = {
	--- Compile one pattern.
	---
	--- ```luau
	--- local sources = assert(glob.Glob.new("src/**/*.rs"))
	--- assert(sources:is_match("src/lua/fs.rs") and not sources:is_match("README.md"))
	--- local _, err = glob.Glob.new("src/[*.rs")
	--- assert(err ~= nil and err.kind == "invalid_pattern")
	--- ```
	new: (pattern: string) -> (Glob?, PatternError?),
}

--- Several compiled patterns, matched at once.
export type GlobSet = {
	--- Whether any pattern of the set matches `path`.
	is_match: (self: GlobSet, path: string) -> boolean,
	--- The positions, from 1, of every pattern of the set that matches `path`.
	matches: (self: GlobSet, path: string) -> { number },
	--- How many patterns the set holds.
	len: (self: GlobSet) -> number,
	--- Whether the set holds no pattern, and so matches nothing.
	is_empty: (self: GlobSet) -> boolean,
}

--- The statics of `GlobSet`.
export type GlobSetStatics = {
	--- Compile a list of patterns into one matcher. One pattern that cannot be compiled refuses the set.
	---
	--- ```luau
	--- local set = assert(glob.GlobSet.new({ "*.rs", "*.toml" }))
	--- assert(set:is_match("Cargo.toml") and set:matches("Cargo.toml")[1] == 2)
	--- ```
	new: (patterns: { string }) -> (GlobSet?, PatternError?),
}

--- The kinds of `PatternError`.
export type PatternErrorKind = "invalid_pattern"

--- Why a pattern cannot be compiled.
export type PatternError =
	--- The pattern is not a glob (an unclosed `[`, say), or is past a bound: 4096 bytes, 256 `{`, 32 levels of
	--- `{...}`.
	{ kind: "invalid_pattern", pattern: string, reason: string, message: string, op: string }

--- What a scan found.
export type Scan = {
	--- The matching paths, sorted, with `/` as the separator on every platform.
	paths: { string },
	--- The entries the walk could not read (a directory without permission): what is under them is not in
	--- `paths`. Empty when everything was read.
	errors: { ScanFailure },
}

--- The kinds of `ScanError`.
export type ScanErrorKind = "invalid_pattern" | "not_found" | "not_a_directory" | "other"

--- Why a scan could not start.
export type ScanError =
	--- The pattern, or one of the `ignore` patterns, cannot be compiled.
	{ kind: "invalid_pattern", pattern: string, reason: string, message: string, op: string }
	--- The directory to scan does not exist.
	| { kind: "not_found", path: string, message: string, op: string }
	--- The path to scan is not a directory.
	| { kind: "not_a_directory", path: string, message: string, op: string }
	--- The directory cannot be resolved for `absolute`.
	| { kind: "other", path: string, reason: string, message: string, op: string }

--- An entry a scan could not read.
export type ScanFailure = {
	--- The entry, relative to nothing: as the walk named it. Empty when the walk had no path to name.
	path: string,
	--- What the operating system said.
	reason: string,
}

--- How a scan walks and what it reports.
export type ScanOptions = {
	--- The directory to scan; the pattern is matched against paths relative to it. The current directory when
	--- not given.
	cwd: string?,
	--- Report absolute paths (the directory resolved, joined with each match) instead of paths relative to
	--- `cwd`. Default: `false`.
	absolute: boolean?,
	--- Report at most this many paths: the first ones in sorted order.
	limit: number?,
	--- Patterns of paths to leave out (`"**/target/**"`). Default: `[]`.
	ignore: { string }?,
	--- Walk into directories that symlinks point at. Default: `false`.
	follow_symlinks: boolean?,
	--- Which entries to report. Default: `"file"`.
	type: EntryType?,
}

local glob: {
	Glob: GlobStatics,
	GlobSet: GlobSetStatics,
	--- Compile `pattern` and test whether `path` matches it.
	---
	--- ```luau
	--- assert(glob.is_match("src/**/*.rs", "src/lua/fs.rs") == true)
	--- assert(glob.is_match("**/*.rs", "src/.cache/foo.rs") == false) -- `.cache` is hidden
	--- ```
	is_match: (pattern: string, path: string) -> (boolean?, PatternError?),
	--- Compile `pattern`, walk a directory (the current one, or `opts.cwd`) and return the paths under it that
	--- match, sorted, relative to the directory unless `opts.absolute`. Files only, unless `opts.type` says
	--- otherwise. An entry the walk cannot read does not fail the scan: it is in the result's `errors`.
	---
	--- ```luau
	--- local found = assert(glob.scan("*.none", { cwd = ".", limit = 10 }))
	--- assert(#found.paths == 0 and #found.errors == 0)
	--- ```
	scan: (pattern: string, opts: ScanOptions?) -> (Scan?, ScanError?),
} = nil :: any

return glob
