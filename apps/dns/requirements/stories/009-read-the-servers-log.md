---
type: story
importance: "Should have"
---

# Read the server's log

As the person who runs my home network, I want to read what the server says, so that I can work out why a name does not resolve.

## Acceptance criteria

- Log shows the server's own lines as text that can be selected.
- With Log Every Question on, each question the server was asked and its answer is listed; with it off, only the server's start-up lines are.
- While the server runs the log refreshes every 2 seconds; with no container it says "The server has no container. It writes here once it is turned on."
- The log is read only; it cannot be cleared or changed here.

## Related

- Design: [DNS window](../designs/002-dns-window.md)
