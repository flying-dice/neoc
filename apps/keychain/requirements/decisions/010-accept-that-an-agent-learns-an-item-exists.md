---
type: decision
decided_on: 2026-11-30
---

# Accept that an agent learns an item exists

An agent's add is refused when the keychain already holds a password for that service and account, with a sentence telling the agent to ask the person. This confirms to the agent that such an item exists, even if the app's list does not show it.

## Rationale

Refusing is required so nothing is overwritten ([Never overwrite a password](002-never-overwrite-a-password.md)), and a refusal that gives no reason would leave the agent retrying. The cost is that an agent can probe whether another program keeps a credential for a service and account it guesses. Only the existence is revealed, never the password, and the agent can already list what the app holds. A generic refusal would reveal less; whether that is worth the lost clarity is an open question on the index. (Judgement, raised by a design review.)

## Related

- Story: [Add an item as an agent](../stories/012-add-an-item-as-an-agent.md)
- Design: [Agent keychain](../designs/001-agent-keychain.md)
- Decision: [Agents add but never read or delete](001-agents-add-but-never-read-or-delete.md)
- Decision: [Never overwrite a password](002-never-overwrite-a-password.md)
