---
type: decision
decided_on: 2026-12-02
---

# Compiled executables carry their grants and never prompt

A compiled executable carries only the `neoc.json` entries, `--allow` flags and allow always answers present when it was built, never allow once answers, and never prompts. Any other module is refused.

## Rationale

An executable is handed to people who cannot be asked, and what it may do should be fixed when it is built and reviewed, not widened at run time.

## Related

- Story: [Compile an app to one executable](../stories/015-compile-an-app-to-one-executable.md)
- Story: [Run a compiled executable under zero trust](../stories/016-run-a-compiled-executable-safely.md)
- Design: [Packages, bundles and compiled executables](../designs/005-package-bundle-and-compile.md)
