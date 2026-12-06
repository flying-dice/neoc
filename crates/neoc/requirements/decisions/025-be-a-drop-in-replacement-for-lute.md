---
type: decision
decided_on: 2026-12-06
---

# Be a drop-in replacement for Lute

Decided by the product owner, 6 December 2026. neoc becomes a drop-in replacement for [Lute](https://github.com/luau-lang/lute), the Luau runtime the Luau team maintains, the way Bun is for Node: Lute compatibility first, then neoc's own library and toolchain on top.

What neoc takes from Lute is that its APIs behave the same: `require` resolution, the native `@lute/*` modules, and the Luau library `@std/*` and `@batteries/*`. neoc does not take Lute's command line or toolchain: it brings its own (`run`, `test`, lint, format, docs, packages). Its own implementation stays on tokio; what a script can observe (results, errors, the order `task` runs threads in) matches Lute, while the engine underneath (libuv in Lute) does not show through the API and is not copied.

## Rationale

An existing official runtime gives people a reason to try neoc with code they already have; conventions neoc invented (the Lua 5.1 `require`, the `std:` / `lib:` / `vnd:` prefixes) gave them none and had to be learned first. Lute's surface is small and its library is written in Luau, so matching it is bounded work, and Lute's own tests measure it. What sets neoc apart (zero trust, the reference-first library, single-file shipping) sits on top and does not need Lute to change.

## Related

- Story: [Run my Lute project on neoc unchanged](../stories/030-run-my-lute-project-unchanged.md)
- Decision: [Lute is neoc's reference](026-lute-is-neocs-reference.md)
- Decision: [Retire the neoc language: neoc runs Luau only](017-retire-the-neoc-language.md), which still holds; this decision says which Luau surface neoc promises
