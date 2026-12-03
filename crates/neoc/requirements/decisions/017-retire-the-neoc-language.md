---
type: decision
decided_on: "before 2026-12-02 (inferred from the code)"
---

# Retire the neoc language: neoc runs Luau only

`neoc` runs Lua and Luau scripts. The earlier `.neoc` language and its subcommands (`build`, `check`, `fmt`, `lsp`, `autosql`, `emit-headers`) are gone, and a `.neoc` path is refused with a plain message before anything runs. The commands that remain are `run`, `init`, `compile` and `bundle`.

## Rationale

One language and one small command line. Saying so plainly is kinder than feeding a retired file to the Luau loader.

## Related

- Story: [Run scripts as plain Luau text](../stories/026-run-scripts-as-plain-luau-text.md)
- Story: [Rely on the exit status and a clean shutdown](../stories/024-rely-on-exit-status.md)
