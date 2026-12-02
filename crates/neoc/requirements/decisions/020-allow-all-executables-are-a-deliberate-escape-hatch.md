---
type: decision
decided_on: 2026-12-02
---

# Allow-all executables are a deliberate escape hatch

Decided by the user. An executable built before zero trust existed, and one built under `-A`, stay allow-all: they load any module. This is kept as it is and documented as a deliberate escape hatch, not a defect.

## Rationale

Some builds need everything and the builder says so with `-A`; older executables keep working. A person who wants a fixed set builds without `-A`.

## Related

- Story: [Run a compiled executable under zero trust](../stories/016-run-a-compiled-executable-safely.md)
- Story: [Compile an app to one executable](../stories/015-compile-an-app-to-one-executable.md)
- Decision: [Compiled executables carry their grants and never prompt](010-compiled-executables-carry-their-grants-and-never-prompt.md)
