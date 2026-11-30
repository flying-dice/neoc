---
type: decision
decided_on: 2026-11-30
---

# A Docker refusal is a state, not an error

When Docker refuses (the port is taken, the image cannot be pulled), the app keeps what the person set, shows the server as Not running with Docker's words as the reason, and offers Retry. It is not shown as a failed action.

## Rationale

The person did nothing wrong and cannot undo it; the useful thing is the reason and a way to try again once they have freed the port.

## Related

- Story: [Recover when the server is not answering](../stories/006-recover-when-the-server-is-not-answering.md)
- Story: [See whether the server is answering](../stories/001-see-whether-the-server-is-answering.md)
- Design: [DNS window](../designs/002-dns-window.md)
