-- The globals neoc adds to Luau's own. A definitions file: point luau-lsp at it with `--definitions` or the
-- editor's `luau-lsp.types.definitionFiles`.

--- The script's arguments, every argument after the script as written, counted from 1; `nil` when none were given.
--- `@lute/process.args` holds the same, after what was run.
declare _NEOC_ARGS: { string }?

--- Runs a full garbage collection (`"collect"`, the default) and returns nothing, or returns the heap's size in whole
--- KiB (`"count"`), as Luau's command line has it. Lute has no `collectgarbage`; an embedder may only count.
declare collectgarbage: ((option: "collect"?) -> ()) & ((option: "count") -> number)

--- Lua 5.1's module table, which neoc keeps for scripts that load their own modules by name (`require("greet")`).
declare package: {
	--- Where `require(name)` looks for a Luau or Lua file: `;`-separated templates in which `?` is the name.
	path: string,
	--- Where `require(name)` looks for a native library: `;`-separated templates in which `?` is the name.
	cpath: string,
	--- The modules loaded so far, by the name they were required by.
	loaded: { [string]: unknown },
	--- Loaders of modules by name, tried before the files.
	preload: { [string]: (name: string) -> ...any },
	--- The searchers `require(name)` tries in turn.
	loaders: { (name: string) -> ...any },
	--- The function `symbol` of the native library at `path`, or with `"*"` only links the library and returns `true`.
	--- When it cannot: `nil`, why, and the stage that failed: `"absent"` (no native libraries here), `"open"` (the
	--- library) or `"init"` (the symbol).
	loadlib: ((path: string, symbol: "*") -> (true?, string?, ("absent" | "open")?))
		& ((path: string, symbol: string) -> (((...any) -> ...any)?, string?, ("absent" | "open" | "init")?)),
	--- Gives `module` the globals for what it does not hold itself.
	seeall: (module: { [any]: any }) -> (),
}

--- Returns its arguments when `value` is neither `nil` nor `false`; otherwise raises `message`, whatever it is. A
--- message that is not a string is raised as it is, so `assert(fs.read(path))` raises the error the call returned.
--- (luau-lsp's own `assert` takes only a string message.)
declare assert: (<T>(value: T?) -> T) & (<T, M, A...>(value: T?, message: M, A...) -> (T, M, A...))
