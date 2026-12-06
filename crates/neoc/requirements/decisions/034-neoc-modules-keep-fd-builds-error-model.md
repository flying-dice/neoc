---
type: decision
decided_on: 2026-12-06
---

# neoc's own and third-party modules keep fd-build's error model

Decided by the product owner, 6 December 2026. `@neoc/*` modules and third-party native modules keep the house error model: wrong usage raises, as a string with Luau's wording and location (`invalid argument #1 to 'read' (string expected, got nil)`), and bad content (input, I/O, the network) returns a typed `nil, err` table the script can inspect. `@lute/*` modules keep Lute's model (plain string errors), because they must behave as Lute's do.

## Rationale

The typed error value is part of what neoc's own library offers over Lute's; Luau's wording for wrong usage keeps argument errors familiar across all three families.

## Related

- Story: [Run my Lute project on neoc unchanged](../stories/030-run-my-lute-project-unchanged.md)
- Decision: [neoc's own library lives under `@neoc/` and stays reference-first](029-neocs-own-library-lives-under-neoc-and-stays-reference-first.md)
