---
type: decision
decided_on: 2026-11-30
---

# Secrets stay in the keychain

Tokens and keychain-backed environment and header values stay in the keychain. A form never shows a stored secret, only "Unchanged", "None" or the item's service and account.

## Rationale

A secret that can be read back from a form can be read from a screenshot, a screen share or a shoulder. Showing only that one exists is enough to decide whether to replace or remove it.

## Related

- Story: [Connect a remote agent](../stories/003-connect-a-remote-agent.md)
- Story: [Give an agent environment and MCP servers](../stories/015-give-an-agent-secrets-and-tools.md)
- Design: [Agents window](../designs/001-agents-window.md)
