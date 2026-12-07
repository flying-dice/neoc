# Bytecode is not verified when it is loaded

- **What:** Luau trusts bytecode it is given, so a crafted chunk can escape the sandbox.
- **neoc:** never runs bytecode from a file, and `@lute/luau`'s `load` accepts only results compiled in the same process: [decision 015](../../crates/neoc/requirements/decisions/015-never-run-luau-bytecode.md).
- **Found:** before 2026-12-02 (decision 015).
