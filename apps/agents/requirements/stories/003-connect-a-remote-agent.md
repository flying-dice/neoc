---
type: story
importance: "Must have"
---

# Connect a remote agent

As a person using VOS, I want to register an agent that already runs somewhere, so that I can chat with it from here.

## Acceptance criteria

- The address accepts only ws:// or wss:// with a host, at most 2,000 characters; anything else is refused beside the field with one sentence and an example (ws://example.com:5424/acp).
- An address that contains a user name or password is refused, and the sentence says to use Token instead.
- The token is optional, at most 4,000 characters, shown masked while typed and kept in the keychain.
- After saving, the Token field shows "Unchanged" when one is stored and "None" when not; the value is never shown again.
- Remove Token appears only when one is stored; after Save the field shows "None".
- Saving an edit that does not touch Token keeps the stored token.
- The work folder starts as "/" and must be absolute.
- A long address scrolls inside its field and is kept whole when saved; where it is only shown (the agent's row and its details) it is cut in the middle so the port and path stay.

## Related

- Design: [Agents window](../designs/001-agents-window.md)
- Decision: [Secrets stay in the keychain](../decisions/006-secrets-stay-in-the-keychain.md)
- Decision: [Check the form as you go, and the world on Save](../decisions/007-check-the-form-as-you-go-and-the-world-on-save.md)
- Decision: [Long content stays inside its box](../decisions/013-long-content-stays-inside-its-box.md)
