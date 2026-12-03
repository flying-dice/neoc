---
type: story
importance: "Must have"
---

# List items as an agent

As an agent, I want to list the services and accounts the person keeps, so that I know what already exists before I add anything.

## Acceptance criteria

- The list returns each item's service and account, sorted by service then account.
- No result ever contains a password, and the operation's description says only the person can look at one.
- The operation changes nothing.

## Related

- Design: [Agent keychain](../designs/001-agent-keychain.md)
- Decision: [Agents add but never read or delete](../decisions/001-agents-add-but-never-read-or-delete.md)
