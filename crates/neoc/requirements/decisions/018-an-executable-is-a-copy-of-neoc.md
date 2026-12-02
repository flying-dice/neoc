---
type: decision
decided_on: "before 2026-12-02 (inferred from the code)"
---

# An executable is a copy of neoc with the app appended

`neoc compile` (and `lib:compile`) makes an executable by copying the running neoc and appending the app, the carried modules and the prebuilt native libraries. The result starts the app directly and never exposes neoc's own command line.

## Rationale

There is no separate runtime to install on the target and no second thing to keep in step with neoc. The consequence is that an executable runs only where the neoc that built it runs (same operating system and processor), is as large as neoc, and extracts its native libraries at start because a shared library cannot be loaded from memory.

## Related

- Story: [Compile an app to one executable](../stories/015-compile-an-app-to-one-executable.md)
- Story: [Run a compiled executable under zero trust](../stories/016-run-a-compiled-executable-safely.md)
- Story: [Pass arguments to a script](../stories/021-pass-arguments-to-a-script.md)
- Design: [Packages, bundles and compiled executables](../designs/005-package-bundle-and-compile.md)
