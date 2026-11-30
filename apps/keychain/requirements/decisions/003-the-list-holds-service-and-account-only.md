---
type: decision
decided_on: 2026-11-30
---

# The list holds service and account only

The app's own list records what each item is for and whose it is, and nothing else. Passwords stay in the machine's own credential store and are read only when the person asks.

## Rationale

A list that never holds passwords cannot leak them through a screenshot, a log or a listing. It also keeps the machine's keychain the single place a password lives.

## Related

- Story: [Browse items](../stories/001-browse-items.md)
- Story: [Show a password](../stories/004-show-a-password.md)
- Design: [Agent keychain](../designs/001-agent-keychain.md)
