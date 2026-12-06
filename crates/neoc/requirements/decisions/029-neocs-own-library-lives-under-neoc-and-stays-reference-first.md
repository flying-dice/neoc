---
type: decision
decided_on: 2026-12-06
---

# neoc's own library lives under `@neoc/` and stays reference-first

Decided by the product owner, 6 December 2026. neoc's built-in modules are required as `@neoc/<name>` beside Lute's `@std/*`, replacing the `std:`, `lib:` and `vnd:` names. They keep the reference-first design: a decoded document, a request or a row set stays in Rust, and the script holds a handle onto it (scalars come out as Luau values, containers as handles). Where `@neoc/*` and `@std/*` cover the same ground (JSON, files, HTTP), both exist with different models, and neoc converts between them exactly (see the design).

## Rationale

Lute's library is value-first: decoding builds tables, and every boundary in its native API is a string or a buffer. That suits the reference-first design: a body arrives as a string, decodes into a handle without building tables, and a handle encodes straight into the next string. The handles are why someone would choose neoc over Lute for payload-heavy work, as Bun's own APIs are beside Node's.

## Related

- Changed story: [Use the built-in modules for common needs](../stories/018-use-built-in-modules.md)
