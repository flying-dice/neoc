-- The globals neoc adds to Luau's own. A definitions file: point luau-lsp at it with `--definitions` or the
-- editor's `luau-lsp.types.definitionFiles`.

--- The script's arguments, every argument after the script as written, counted from 1; `nil` when none were given.
--- `@lute/process.args` holds the same, after what was run.
declare _NEOC_ARGS: { string }?
