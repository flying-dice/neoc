---
type: decision
decided_on: 2026-12-02
---

# Deny modules by default, per module

As under Deno, a run can use only the modules it was allowed. Pure Luau needs nothing. The unit of permission is the module, not the capability inside it.

## Rationale

A script from a stranger, a pipeline or a colleague should not reach the file system or the network because it was run. Per-module granularity is simple to read in a flag, a file and a prompt. The cost is that allowing a module trusts the script with all it can do (`std:fs` reaches every file the user can); this is a consent mechanism, not an operating system sandbox.

## Related

- Story: [Run a script with only the modules it was allowed](../stories/001-run-with-only-allowed-modules.md)
- Story: [Grant modules with flags](../stories/003-grant-modules-with-flags.md)
- Story: [Run a compiled executable under zero trust](../stories/016-run-a-compiled-executable-safely.md)
- Design: [Permission prompt and refusal](../designs/001-permission-prompt-and-refusal.md)
