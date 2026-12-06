---
type: decision
decided_on: 2026-12-06
---

# Run Lute's own Luau library unchanged

Decided by the product owner, 6 December 2026. neoc provides `@std/*` and `@batteries/*` by running Lute's own Luau source, pinned to the same Lute release as the reference, embedded in the binary and never edited. neoc implements only the native `@lute/*` modules that library is written on. Lute's MIT licence notice ships with neoc.

## Rationale

The library is the strictest check that the native layer behaves exactly as Lute's: when Lute's own Luau misbehaves on neoc, the native layer is wrong, because the Luau is Lute's. It also keeps one source of truth: a reimplementation would drift from Lute with every release. A failing test is either a native difference to fix or a Lute bug to report upstream, never a local patch.

## Related

