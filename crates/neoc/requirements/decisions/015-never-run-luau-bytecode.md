---
type: decision
decided_on: "before 2026-12-02 (inferred from the code)"
---

# Never run Luau bytecode

`neoc run` loads a `.lua` or `.luau` file as text only. A file that holds compiled bytecode is refused.

## Rationale

Luau does not verify bytecode when it loads it, so a crafted chunk escapes the sandbox and with it the module permissions. Refusing it keeps "a script reaches nothing except through `require`" true for any file a person is handed.

## Related

- Story: [Run scripts as plain Luau text](../stories/026-run-scripts-as-plain-luau-text.md)
- Story: [Run a script with only the modules it was allowed](../stories/001-run-with-only-allowed-modules.md)
