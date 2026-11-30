---
type: decision
decided_on: 2026-11-30
---

# An empty password adopts an existing item

Leaving the password empty when adding lists an item the keychain already holds, changing nothing in it. A typed password keeps a new one.

## Rationale

(Judgement, not researched.) A person may already have passwords in the keychain. Adopting them needs no second field or mode: the footer under the fields explains the empty case. Agents must supply a password, so they cannot adopt.

## Related

- Story: [Add an item](../stories/006-add-an-item.md)
- Story: [Adopt an existing item](../stories/007-adopt-an-existing-item.md)
- Design: [Keychain window](../designs/002-keychain-window.md)
