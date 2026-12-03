---
type: story
importance: "Must have"
---

# See whether the server is answering

As the person who runs my home network, I want to see at a glance whether the DNS server is answering and on which port, so that I know my machines can find each other.

## Acceptance criteria

- The Overview shows one of: Off, Turning off, Working, Answering on port N, Running with older settings, Restarting, Not running, or Docker unreachable.
- A coloured dot accompanies the words and is never the only signal: the same sentence is readable without colour.
- Where the sidebar is on screen its Overview row shows the same sentence under its title; where it is hidden (below 900 points) the sentence is one step away.
- The status follows a change made outside the window within 2 seconds of the change reaching the app (see story 015).

## Related

- Design: [DNS window](../designs/002-dns-window.md)
- Decision: [A Docker refusal is a state, not an error](../decisions/003-a-docker-refusal-is-a-state-not-an-error.md)
- Decision: [Sidebar, list and detail that collapse to a stack](../decisions/006-sidebar-list-detail-that-collapses-to-a-stack.md)
