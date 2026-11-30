---
type: story
importance: "Should have"
---

# See changes made elsewhere

As the person who runs my home network, I want the window to follow changes made by an agent, another window or Docker, so that I never act on a stale picture.

## Acceptance criteria

- A name added or removed by an agent shows in an open window within 2 seconds of the change reaching the app.
- A server that stops or restarts outside the app shows its new status and warning in the same time.
- The window refreshes by itself when the app reconnects to the host.
- A name open in the detail that was removed elsewhere closes the detail.

## Related

- Design: [DNS window](../designs/002-dns-window.md)
- Design: [Agent DNS](../designs/001-agent-dns.md)
