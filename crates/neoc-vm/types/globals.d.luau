-- The globals neoc adds to Luau's own. A definitions file: point luau-lsp at it with `--definitions` or the
-- editor's `luau-lsp.types.definitionFiles`.

--- The script's arguments, every argument after the script as written, counted from 1; `nil` when none were given.
--- `@lute/process.args` holds the same, after what was run.
declare _NEOC_ARGS: { string }?

--- Returns its arguments when `value` is neither `nil` nor `false`; otherwise raises `message`, whatever it is. A
--- message that is not a string is raised as it is, so `assert(fs.read(path))` raises the error the call returned.
--- (luau-lsp's own `assert` takes only a string message.)
declare assert: (<T>(value: T?) -> T) & (<T, M, A...>(value: T?, message: M, A...) -> (T, M, A...))
