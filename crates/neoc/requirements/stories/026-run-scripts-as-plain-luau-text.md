---
type: story
importance: "Should have"
---

# Run scripts as plain Luau text

As a product engineer, I want `neoc run` to accept the files Lua people already have and to refuse what cannot be trusted, so that an executable script works and a crafted file cannot escape the module rules.

## Acceptance criteria

- A script starting with a shebang line (`#!/usr/bin/env neoc`), or saved with a byte-order mark, runs, and an error on its line 3 still says line 3.
- Luau type annotations, string interpolation and `continue` are accepted; annotations are not checked at run time.
- A file that holds compiled bytecode is refused (the message says it is binary) and never run.
- A path ending in `.neoc` is refused before anything runs, with a plain message that `neoc run` runs Lua scripts only.
- The old subcommands and flags of the retired language (`check`, `fmt`, `lsp`, `--lua`, `--neoc` and others) are command-line usage errors. `build` is not one of them: it is the production command that seals a project into an app archive ([story 033](033-ship-an-app-for-each-target.md)).

**Status today:** met 1, 2, 3, 4, 5.

*Inferred from the code and its tests.*

## Related

- Decision: [Never run Luau bytecode](../decisions/015-never-run-luau-bytecode.md)
- Decision: [Retire the neoc language: neoc runs Luau only](../decisions/017-retire-the-neoc-language.md)
