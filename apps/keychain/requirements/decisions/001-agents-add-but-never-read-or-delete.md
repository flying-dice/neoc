---
type: decision
decided_on: 2026-11-30
---

# Agents add but never read or delete

Agents can list the services and accounts and add an item. They cannot see a password and cannot delete an item. Reading and deleting stay with the person.

## Rationale

A password is the most sensitive text the machine holds. An agent that could read them could carry them into any conversation. Letting agents add means an agent given a credential can hand it over safely; letting them delete could destroy something the person has no copy of.

## Related

- Story: [List items as an agent](../stories/011-list-items-as-an-agent.md)
- Story: [Add an item as an agent](../stories/012-add-an-item-as-an-agent.md)
- Design: [Agent keychain](../designs/001-agent-keychain.md)
