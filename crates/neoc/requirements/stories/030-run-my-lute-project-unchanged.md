---
type: story
importance: "Must have"
---

# Run my Lute project on neoc unchanged

As a Lute user, I want to run my project's scripts with neoc without changing their source, so that I can switch runtimes and keep my code.

## Acceptance criteria

- Lute's own tests at the pinned Lute release (`tests/std`, `tests/lute`, `tests/batteries`) pass when run on neoc.
- A script that requires only `@std`, `@batteries`, `@lute` and its own files gives the same output and exit status under `neoc run` as under `lute run`.

**Status today:** in progress, one slice at a time.

## How we get there

Slice by slice: each slice makes one more of Lute's test files pass, and the next slice is the next failing file. Decisions are made when a slice runs into them.

- [x] Plan: decisions [025](../decisions/025-be-a-drop-in-replacement-for-lute.md) to [029](../decisions/029-neocs-own-library-lives-under-neoc-and-stays-reference-first.md).
- [x] Slice 1: [Use Lute's JSON library unchanged](031-use-lutes-json-library-unchanged.md).

Backlog, unordered, refined when reached: running Lute's own test files (a test runner for `@std/test`, starting with `json.test.luau`, which also needs `@std/fs` and `@std/path`); the rest of the pure-Luau `@std` modules; the native `@lute/*` modules one at a time; `task` ordering on tokio; Luau native code generation and the performance comparison against Lute; `@neoc/` names and conversion between `@neoc/json` handles and Lute's values; zero trust for `@lute/*`; the parser and compiler APIs.

## Related

- Decision: [Be a drop-in replacement for Lute](../decisions/025-be-a-drop-in-replacement-for-lute.md)
- Decision: [Lute is neoc's reference](../decisions/026-lute-is-neocs-reference.md)
